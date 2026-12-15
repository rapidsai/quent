// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { createHash } from 'node:crypto';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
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

  it('defaults to the single registered source, omits timeline limitations on resources, and stays out of loop', async () => {
    const write = vi.spyOn(process.stdout, 'write').mockImplementation(() => true);

    for (const command of [
      resourcesCommand,
      entitiesCommand,
      singleTimelineCommand,
      bulkTimelinesCommand,
    ]) {
      expect(command.availableInLoop).toBe(false);
      expect(command.promptsWhenOmitted).toEqual([]);
    }

    await runWithApi(resourcesCommand, ['--engine', 'engine-1', '--query', 'query-1', '--json'], {
      fetchQueryBundle: vi.fn().mockResolvedValue(bundle),
    });

    expect(output(write).data.limitations).toEqual([]);
  });

  it('fails fast with typed errors on missing or invalid flags before contacting sources', async () => {
    const fetchMock = vi.fn();
    vi.stubGlobal('fetch', fetchMock);
    try {
      await expect(
        entitiesCommand.run(['--engine', 'engine-1', '--query', 'query-1', '--json'])
      ).rejects.toMatchObject({ code: 'missing_selection' });
      await expect(
        entitiesCommand.run([
          '--engine',
          'engine-1',
          '--query',
          'query-1',
          '--start',
          '5',
          '--end',
          '2',
          '--json',
        ])
      ).rejects.toMatchObject({ code: 'usage' });
      expect(fetchMock).not.toHaveBeenCalled();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('preserves request-file filters in timeline deep links', async () => {
    const dir = await mkdtemp(join(tmpdir(), 'quent-cli-req-'));
    const requestPath = join(dir, 'single.json');
    await writeFile(
      requestPath,
      JSON.stringify({
        entry: {
          Resource: {
            resource_id: 'task-1',
            long_entities_threshold_s: null,
            entity_filter: { entity_type_name: 'TaskState' },
            config: { start: 1, end: 4, num_bins: 50 },
            application: { operator_ids: ['operator-9'] },
          },
        },
        app_params: { query_id: 'query-1' },
      })
    );
    const write = vi.spyOn(process.stdout, 'write').mockImplementation(() => true);

    try {
      await runWithApi(
        singleTimelineCommand,
        ['--engine', 'engine-1', '--query', 'query-1', '--request-file', requestPath, '--json'],
        {
          fetchQueryBundle: vi.fn().mockResolvedValue(bundle),
          fetchSingleTimeline: vi.fn().mockResolvedValue({ timeline: 'ok' }),
        }
      );

      const state = decodeDeepLink(output(write).data.deepLink);
      expect(state.selection).toEqual({ operatorNodeIds: ['operator-9'] });
      expect(state.resources.resourceFilter).toEqual({
        resourceTypes: ['Task'],
        fsmTypes: ['TaskState'],
        showOthers: true,
      });
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  });

  it('preserves raw bulk evidence when the encoded deep link exceeds 2,048 characters', async () => {
    const write = vi.spyOn(process.stdout, 'write').mockImplementation(() => true);
    const manyResources = Array.from({ length: 80 }, (_, i) =>
      createHash('sha256').update(`resource-${i}`).digest('hex')
    );
    const responsePayload = { timelines: { ok: true } };

    await runWithApi(
      bulkTimelinesCommand,
      [
        ...commonArgs(),
        '--start',
        '0',
        '--end',
        '10',
        '--fsm-type',
        'TaskState',
        ...manyResources.flatMap(id => ['--resource', id]),
      ],
      {
        fetchQueryBundle: vi.fn().mockResolvedValue(bundle),
        fetchBulkTimelines: vi.fn().mockResolvedValue(responsePayload),
      }
    );

    const data = output(write).data;
    expect(data.response).toEqual(responsePayload);
    expect(data.deepLink).toBeUndefined();
    expect(data.limitations).toContain(
      'Deep link omitted because the encoded state URL exceeded 2,048 characters.'
    );
  });
});
