// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { gunzipSync } from 'node:zlib';
import type { EntityRef, QueryBundle } from '@quent/utils';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { AskCommand } from './askCommand.types';
import { withQuerySources, withReusableQuerySources, type QuerySourceApi } from './querySources';
import {
  bulkTimelinesCommand,
  entitiesCommand,
  resourcesCommand,
  singleTimelineCommand,
} from './rawEvidenceCommands';

const bundle = {
  query_id: 'query-1',
  duration_s: 10,
  resource_tree: {
    ResourceGroup: {
      id: { Engine: 'engine-1' },
      children: [
        {
          ResourceGroup: {
            id: { ResourceGroup: 'tasks' },
            children: [{ Resource: { Resource: 'task-1' } }, { Resource: { Resource: 'task-2' } }],
          },
        },
      ],
    },
  },
  entities: {
    engine: { id: 'engine-1', instance_name: 'Engine' },
    query: { id: 'query-1', instance_name: 'Query' },
    workers: {},
    plans: {},
    operators: {},
    ports: {},
    resource_types: { Task: { type_name: 'Task' } },
    resource_group_types: {},
    resources: {
      'task-1': {
        id: 'task-1',
        instance_name: 'Task 1',
        type_name: 'Task',
        parent_group_id: 'tasks',
      },
      'task-2': {
        id: 'task-2',
        instance_name: 'Task 2',
        type_name: 'Task',
        parent_group_id: 'tasks',
      },
    },
    resource_groups: {
      tasks: {
        id: 'tasks',
        type_name: 'Tasks',
        instance_name: 'Tasks',
        parent_group_id: null,
      },
    },
    fsm_types: { TaskState: { type_name: 'TaskState' } },
  },
} as unknown as QueryBundle<EntityRef>;

function output(write: ReturnType<typeof vi.spyOn>) {
  return JSON.parse(String(write.mock.calls[0]![0]));
}

function decodeDeepLink(link: string) {
  const encoded = new URL(link).searchParams.get('s')!.slice(3);
  return JSON.parse(gunzipSync(Buffer.from(encoded, 'base64url')).toString('utf8'));
}

function commonArgs() {
  return ['--source', 'local', '--engine', 'engine-1', '--query', 'query-1', '--json'];
}

function runWithApi(command: AskCommand, args: string[], api: Partial<QuerySourceApi>) {
  return withReusableQuerySources(() =>
    withQuerySources({ 'api-base': 'http://local.test/api' }, vi.fn(), () => command.run(args), {
      createApi: () => api as QuerySourceApi,
      launch: vi.fn(),
      stop: vi.fn().mockResolvedValue(undefined),
    })
  );
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe('raw evidence commands', () => {
  it('flattens resource hierarchy metadata and parent paths', async () => {
    const write = vi.spyOn(process.stdout, 'write').mockImplementation(() => true);

    await runWithApi(resourcesCommand, commonArgs(), {
      fetchQueryBundle: vi.fn().mockResolvedValue(bundle),
    });

    const data = output(write).data;
    expect(data.response.resource_paths).toEqual({
      'engine-1': ['engine-1'],
      tasks: ['engine-1', 'tasks'],
      'task-1': ['engine-1', 'tasks', 'task-1'],
      'task-2': ['engine-1', 'tasks', 'task-2'],
    });
    expect(data.response.rows).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          id: 'task-1',
          kind: 'Resource',
          typeName: 'Task',
          parentPath: ['engine-1', 'tasks'],
        }),
      ])
    );
  });

  it('builds an entity request and selected-entity deep link from flags', async () => {
    const fetchEntityList = vi.fn().mockResolvedValue({
      items: [
        {
          entity: { id: 'entity-1', type_name: 'TaskState', transitions: [] },
          usage_duration_s: 4,
        },
      ],
      total: 1,
    });
    const write = vi.spyOn(process.stdout, 'write').mockImplementation(() => true);

    await runWithApi(
      entitiesCommand,
      [
        ...commonArgs(),
        '--start',
        '1',
        '--end',
        '6',
        '--resource',
        'task-1',
        '--fsm-type',
        'TaskState',
        '--operator',
        'operator-1',
        '--min-usage',
        '0.5',
        '--select-first',
      ],
      { fetchEntityList }
    );

    expect(fetchEntityList).toHaveBeenCalledWith(
      'engine-1',
      expect.objectContaining({
        entry: expect.objectContaining({
          window: { start: 1, end: 6 },
          filter: {
            scope: { Resource: { resource_id: 'task-1' } },
            entity_type_name: 'TaskState',
            min_usage_s: 0.5,
          },
          application: { operator_ids: ['operator-1'] },
        }),
      })
    );
    const state = decodeDeepLink(output(write).data.deepLink);
    expect(state.entities).toMatchObject({
      resourceId: 'task-1',
      selectedEntityId: 'entity-1',
      entityType: 'TaskState',
      window: { start: 1, end: 6 },
    });
  });

  it('builds one targeted timeline request and detailed row state', async () => {
    const fetchSingleTimeline = vi.fn().mockResolvedValue({ timeline: 'single' });
    const write = vi.spyOn(process.stdout, 'write').mockImplementation(() => true);

    await runWithApi(
      singleTimelineCommand,
      [
        ...commonArgs(),
        '--start',
        '2',
        '--end',
        '8',
        '--resource',
        'task-1',
        '--fsm-type',
        'TaskState',
        '--operator',
        'operator-1',
        '--bins',
        '200',
        '--long-entity-threshold',
        '0.25',
        '--selected-entity',
        'entity-1',
      ],
      { fetchQueryBundle: vi.fn().mockResolvedValue(bundle), fetchSingleTimeline }
    );

    expect(fetchSingleTimeline).toHaveBeenCalledWith(
      'engine-1',
      {
        entry: {
          Resource: {
            resource_id: 'task-1',
            long_entities_threshold_s: 0.25,
            entity_filter: { entity_type_name: 'TaskState' },
            config: { start: 2, end: 8, num_bins: 200 },
            application: { operator_ids: ['operator-1'] },
          },
        },
        app_params: { query_id: 'query-1' },
      },
      10
    );
    const state = decodeDeepLink(output(write).data.deepLink);
    expect(state.timeline).toEqual({
      zoomRange: { start: 2, end: 8 },
      selectedEntityId: 'entity-1',
    });
    expect(state.resources).toMatchObject({
      expandedRowIds: ['engine-1', 'tasks', 'task-1', '__long_entities_disclosure__task-1'],
      pinnedRowIds: ['task-1'],
      rootResourceType: 'Task',
      resourceFilter: {
        resourceTypes: ['Task'],
        fsmTypes: ['TaskState'],
        showOthers: true,
      },
    });
  });

  it('builds bulk requests for repeated resources', async () => {
    const fetchBulkTimelines = vi.fn().mockResolvedValue({ timelines: {} });
    const write = vi.spyOn(process.stdout, 'write').mockImplementation(() => true);

    await runWithApi(
      bulkTimelinesCommand,
      [
        ...commonArgs(),
        '--start',
        '0',
        '--end',
        '10',
        '--resource',
        'task-1',
        '--resource',
        'task-2',
        '--fsm-type',
        'TaskState',
      ],
      { fetchQueryBundle: vi.fn().mockResolvedValue(bundle), fetchBulkTimelines }
    );

    const request = fetchBulkTimelines.mock.calls[0]![1];
    expect(Object.keys(request.entries)).toEqual(['task-1', 'task-2']);
    expect(request.entries['task-1'].Resource.config).toEqual({
      start: 0,
      end: 10,
      num_bins: 1000,
    });
    const state = decodeDeepLink(output(write).data.deepLink);
    expect(state.resources.expandedRowIds).toEqual(['engine-1', 'tasks', 'task-1', 'task-2']);
  });
});
