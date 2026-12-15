// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { readFile } from 'node:fs/promises';
import { parseArgs } from 'node:util';
import {
  parseJsonWithBigInt,
  type BulkTimelineRequest,
  type EntityListRequest,
  type EntityRef,
  type OperatorFilter,
  type QueryBundle,
  type QueryFilter,
  type ResourceTree,
  type SingleTimelineRequest,
  type TimelineRequest,
} from '@quent/utils';
import { renderCommandUsage, type AskCommand, type CliOptionDescriptor } from './askCommand.types';
import { buildEvidenceDeepLink, type QueryEvidenceDeepLinkState } from './deepLink';
import { CliError, missingSelection } from './cliErrors';
import { machineResult, serializeMachineOutput } from './machineOutput';
import {
  findQuerySource,
  ids,
  inputDatabaseRunIds,
  optionalId,
  querySourceOptionDescriptors,
  querySourceOptions,
  withQuerySources,
  type QuerySource,
  type QuerySourceCliValue,
} from './querySources';

type Values = Record<string, QuerySourceCliValue>;

const selectionOptions = [
  ...querySourceOptionDescriptors,
  {
    name: 'source',
    type: 'string',
    valueName: 'ID',
    description: 'Query source when multiple sources are available.',
  },
  {
    name: 'engine',
    type: 'string',
    valueName: 'ID',
    description: 'Engine ID.',
    requiredInNonInteractive: true,
  },
  {
    name: 'query',
    type: 'string',
    valueName: 'ID',
    description: 'Query ID.',
    requiredInNonInteractive: true,
  },
] satisfies readonly CliOptionDescriptor[];

const windowOptions = [
  {
    name: 'start',
    type: 'string',
    valueName: 'SECONDS',
    description: 'Evidence window start in query-relative seconds.',
    requiredInNonInteractive: true,
  },
  {
    name: 'end',
    type: 'string',
    valueName: 'SECONDS',
    description: 'Evidence window end in query-relative seconds.',
    requiredInNonInteractive: true,
  },
] satisfies readonly CliOptionDescriptor[];

const filterOptions = [
  {
    name: 'resource',
    type: 'string',
    valueName: 'ID',
    multiple: true,
    description: 'Resource ID; repeat for bulk timelines.',
  },
  {
    name: 'resource-group',
    type: 'string',
    valueName: 'ID',
    multiple: true,
    description: 'Resource-group ID; repeat for bulk timelines.',
  },
  {
    name: 'resource-type',
    type: 'string',
    valueName: 'TYPE',
    description: 'Resource type for resource-group timelines and deep-link rows.',
  },
  {
    name: 'fsm-type',
    type: 'string',
    valueName: 'TYPE',
    description: 'FSM entity type filter.',
  },
  {
    name: 'operator',
    type: 'string',
    valueName: 'ID',
    multiple: true,
    description: 'Operator ID filter; repeat to select multiple operators.',
  },
] satisfies readonly CliOptionDescriptor[];

const deepLinkOptions = [
  {
    name: 'base',
    type: 'string',
    valueName: 'URL',
    description: 'Quent UI base; defaults to the selected source viewer.',
  },
  {
    name: 'selected-entity',
    type: 'string',
    valueName: 'ID',
    description: 'Entity selected in the generated deep link.',
  },
] satisfies readonly CliOptionDescriptor[];

const jsonOption = {
  name: 'json',
  type: 'boolean',
  description: 'Emit versioned JSON.',
} as const;

function required(values: Values, name: string): string {
  const value = optionalId(values[name]);
  if (!value) throw missingSelection(`Raw evidence commands require --${name}.`);
  return value;
}

function numberValue(
  values: Values,
  name: string,
  options: { defaultValue?: number; integer?: boolean; minimum?: number } = {}
): number {
  const text = optionalId(values[name]);
  if (text === undefined) {
    if (options.defaultValue !== undefined) return options.defaultValue;
    throw missingSelection(`Raw evidence commands require --${name}.`);
  }
  const result = Number(text);
  const minimum = options.minimum ?? 0;
  if (
    !Number.isFinite(result) ||
    result < minimum ||
    (options.integer === true && !Number.isInteger(result))
  ) {
    throw new CliError(
      `--${name} must be a finite ${options.integer ? 'integer ' : ''}>= ${minimum}.`,
      'usage'
    );
  }
  return result;
}

async function rawRequest<T>(values: Values): Promise<T | null> {
  const path = optionalId(values['request-file']);
  if (!path) return null;
  return parseJsonWithBigInt<T>(await readFile(path, 'utf8'));
}

function queryPath(base: string, engineId: string, queryId: string, tab: string): string {
  return `${base.replace(/\/+$/u, '')}/profile/engine/${engineId}/query/${queryId}/${tab}`;
}

function entityRefId(reference: EntityRef): string {
  const value = Object.values(reference)[0];
  return typeof value === 'string' ? value : value.id;
}

function entityRefKind(reference: EntityRef): string {
  return Object.keys(reference)[0]!;
}

function resourcePaths(tree: ResourceTree<EntityRef>): Map<string, string[]> {
  const paths = new Map<string, string[]>();
  const visit = (node: ResourceTree<EntityRef>, ancestors: string[]) => {
    if ('Resource' in node) {
      const id = entityRefId(node.Resource);
      paths.set(id, [...ancestors, id]);
      return;
    }
    const id = entityRefId(node.ResourceGroup.id);
    const path = [...ancestors, id];
    paths.set(id, path);
    node.ResourceGroup.children.forEach(child => visit(child, path));
  };
  visit(tree, []);
  return paths;
}

function resourceRows(bundle: QueryBundle<EntityRef>) {
  const rows: Array<{
    id: string;
    kind: string;
    isGroup: boolean;
    parentPath: string[];
    path: string[];
    instanceName: string | null;
    typeName: string | null;
  }> = [];
  const metadata = (reference: EntityRef, isGroup: boolean) => {
    const id = entityRefId(reference);
    const kind = entityRefKind(reference);
    if (isGroup) {
      const entity =
        kind === 'Engine'
          ? bundle.entities.engine
          : kind === 'Query'
            ? bundle.entities.query
            : kind === 'Worker'
              ? bundle.entities.workers[id]
              : kind === 'Plan'
                ? bundle.entities.plans[id]
                : kind === 'Operator'
                  ? bundle.entities.operators[id]
                  : kind === 'Port'
                    ? bundle.entities.ports[id]
                    : bundle.entities.resource_groups[id];
      return {
        instanceName: entity?.instance_name ?? null,
        typeName:
          'type_name' in (entity ?? {}) ? (entity as { type_name: string }).type_name : kind,
      };
    }
    const entity = bundle.entities.resources[id];
    return {
      instanceName: entity?.instance_name ?? null,
      typeName: entity?.type_name ?? null,
    };
  };
  const visit = (node: ResourceTree<EntityRef>, ancestors: string[]) => {
    const isGroup = 'ResourceGroup' in node;
    const reference = isGroup ? node.ResourceGroup.id : node.Resource;
    const id = entityRefId(reference);
    rows.push({
      id,
      kind: entityRefKind(reference),
      isGroup,
      parentPath: ancestors,
      path: [...ancestors, id],
      ...metadata(reference, isGroup),
    });
    if (isGroup) {
      node.ResourceGroup.children.forEach(child => visit(child, [...ancestors, id]));
    }
  };
  visit(bundle.resource_tree, []);
  return rows;
}

function validateRequestQuery(requestQueryId: string, queryId: string): void {
  if (requestQueryId !== queryId) {
    throw new CliError(
      `The raw request query_id "${requestQueryId}" does not match --query "${queryId}".`,
      'usage'
    );
  }
}

function rejectRawRequestFlags(values: Values, names: readonly string[]): void {
  if (!optionalId(values['request-file'])) return;
  const conflicts = names.filter(name => values[name] !== undefined);
  if (conflicts.length > 0) {
    throw new CliError(
      `--request-file is mutually exclusive with --${conflicts.join(', --')}.`,
      'usage'
    );
  }
}

async function selected(
  values: Values,
  run: (source: QuerySource, engineId: string, queryId: string) => Promise<void>
): Promise<void> {
  const engineId = required(values, 'engine');
  const queryId = required(values, 'query');
  const requestedSource = optionalId(values.source);
  await withQuerySources(values, inputDatabaseRunIds, async ({ sources }) => {
    const source = requestedSource
      ? findQuerySource(sources, requestedSource)
      : sources.length === 1
        ? sources[0]!
        : (() => {
            throw missingSelection(
              'Raw evidence commands require --source when multiple sources are available.'
            );
          })();
    await run(source, engineId, queryId);
  });
}

function tryBuildEvidenceDeepLink(build: () => string): { deepLink?: string; limitation?: string } {
  try {
    return { deepLink: build() };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (message.includes('exceeds 2,048 characters')) {
      return {
        limitation: 'Deep link omitted because the encoded state URL exceeded 2,048 characters.',
      };
    }
    throw error;
  }
}

function commonParseOptions() {
  return {
    ...querySourceOptions,
    source: { type: 'string' as const },
    engine: { type: 'string' as const },
    query: { type: 'string' as const },
    base: { type: 'string' as const },
    json: { type: 'boolean' as const },
  };
}

function evidenceOutput(
  command: string,
  values: Values,
  source: QuerySource,
  engineId: string,
  queryId: string,
  request: unknown,
  response: unknown,
  deepLink?: string,
  limitations: string[] = []
): void {
  const data = {
    evidence: {
      class: 'observed',
      explanation: 'The request and response are preserved from the selected Quent REST source.',
    },
    source: { id: source.id, label: source.label, appBaseUrl: source.appBaseUrl },
    engineId,
    queryId,
    request,
    response,
    ...(deepLink ? { deepLink } : {}),
    limitations,
  };
  process.stdout.write(
    values.json
      ? serializeMachineOutput(machineResult(command, data))
      : `${JSON.stringify(
          data,
          (_key, value) => (typeof value === 'bigint' ? value.toString() : value),
          2
        )}\n`
  );
}

const TIMELINE_LIMITATION =
  'Timeline bins aggregate activity and do not identify a causal subsystem by themselves.';

export const resourcesCommand: AskCommand = {
  id: 'resources',
  explanation: 'Lists a query resource hierarchy, types, and stable parent paths.',
  usage: renderCommandUsage('resources', [...selectionOptions, jsonOption]),
  options: [...selectionOptions, jsonOption],
  outputSchema: 'schemas/raw-evidence-output.schema.json',
  promptsWhenOmitted: [],
  availableInLoop: false,
  async run(args) {
    const { values } = parseArgs({
      args,
      allowPositionals: false,
      options: { ...commonParseOptions() },
    });
    await selected(values, async (source, engineId, queryId) => {
      const bundle = await source.api.fetchQueryBundle(engineId, queryId);
      const paths = resourcePaths(bundle.resource_tree);
      const response = {
        resource_tree: bundle.resource_tree,
        resource_paths: Object.fromEntries(paths),
        rows: resourceRows(bundle),
        resources: bundle.entities.resources,
        resource_groups: bundle.entities.resource_groups,
        resource_types: bundle.entities.resource_types,
        resource_group_types: bundle.entities.resource_group_types,
        fsm_types: bundle.entities.fsm_types,
      };
      evidenceOutput('resources', values, source, engineId, queryId, null, response);
    });
  },
};

const entityOptions = [
  ...selectionOptions,
  ...windowOptions,
  ...filterOptions,
  {
    name: 'min-usage',
    type: 'string',
    valueName: 'SECONDS',
    description: 'Minimum longest resource usage duration.',
  },
  {
    name: 'page',
    type: 'string',
    valueName: 'N',
    description: 'Zero-based result page (default: 0).',
  },
  {
    name: 'page-size',
    type: 'string',
    valueName: 'N',
    description: 'Maximum entities returned (default: 100).',
  },
  {
    name: 'request-file',
    type: 'string',
    valueName: 'PATH',
    description: 'Raw EntityListRequest JSON; mutually exclusive with request flags.',
  },
  {
    name: 'select-first',
    type: 'boolean',
    description: 'Select the first returned entity in the deep link.',
  },
  ...deepLinkOptions,
  jsonOption,
] satisfies readonly CliOptionDescriptor[];

export const entitiesCommand: AskCommand = {
  id: 'entities',
  explanation: 'Lists exact query entities and state transitions for a bounded evidence window.',
  usage: renderCommandUsage('entities', entityOptions),
  options: entityOptions,
  outputSchema: 'schemas/raw-evidence-output.schema.json',
  promptsWhenOmitted: [],
  availableInLoop: false,
  async run(args) {
    const { values } = parseArgs({
      args,
      allowPositionals: false,
      options: {
        ...commonParseOptions(),
        start: { type: 'string' },
        end: { type: 'string' },
        resource: { type: 'string', multiple: true },
        'resource-group': { type: 'string', multiple: true },
        'resource-type': { type: 'string' },
        'fsm-type': { type: 'string' },
        operator: { type: 'string', multiple: true },
        'min-usage': { type: 'string' },
        page: { type: 'string' },
        'page-size': { type: 'string' },
        'request-file': { type: 'string' },
        'select-first': { type: 'boolean' },
        'selected-entity': { type: 'string' },
      },
    });
    const queryId = required(values, 'query');
    required(values, 'engine');
    rejectRawRequestFlags(values, [
      'start',
      'end',
      'resource',
      'resource-group',
      'resource-type',
      'fsm-type',
      'operator',
      'min-usage',
      'page',
      'page-size',
    ]);
    const fromFile = await rawRequest<EntityListRequest<QueryFilter, OperatorFilter>>(values);
    const resources = ids(values.resource);
    const groups = ids(values['resource-group']);
    if (resources.length > 1 || groups.length > 1 || (resources.length && groups.length)) {
      throw new CliError('entities accepts one --resource or one --resource-group.', 'usage');
    }
    const start = fromFile ? null : numberValue(values, 'start');
    const end = fromFile ? null : numberValue(values, 'end');
    if (start !== null && end !== null && end <= start) {
      throw new CliError('--end must be greater than --start.', 'usage');
    }
    const resourceType = optionalId(values['resource-type']);
    const scope =
      resources.length === 1
        ? { Resource: { resource_id: resources[0]! } }
        : groups.length === 1
          ? {
              ResourceGroup: {
                resource_group_id: groups[0]!,
                resource_type_name: resourceType ?? required(values, 'resource-type'),
              },
            }
          : null;
    const request: EntityListRequest<QueryFilter, OperatorFilter> =
      fromFile ??
      ({
        entry: {
          window: { start: start!, end: end! },
          filter: {
            scope,
            entity_type_name: optionalId(values['fsm-type']) ?? null,
            min_usage_s: optionalId(values['min-usage']) ? numberValue(values, 'min-usage') : null,
          },
          sort: { key: 'UsageDuration', dir: 'Desc' },
          page: {
            page: numberValue(values, 'page', { defaultValue: 0, integer: true }),
            max: numberValue(values, 'page-size', {
              defaultValue: 100,
              integer: true,
              minimum: 1,
            }),
          },
          application: { operator_ids: ids(values.operator) },
        },
        app_params: { query_id: queryId },
      } satisfies EntityListRequest<QueryFilter, OperatorFilter>);
    validateRequestQuery(request.app_params.query_id, queryId);
    await selected(values, async (source, engineId, selectedQueryId) => {
      const response = await source.api.fetchEntityList(engineId, request);
      const explicitEntity = optionalId(values['selected-entity']);
      const selectedEntity =
        explicitEntity ??
        (values['select-first'] === true ? response.items[0]?.entity.id : undefined);
      const requestScope = request.entry.filter.scope;
      const selectedResource =
        requestScope && 'Resource' in requestScope && requestScope.Resource
          ? requestScope.Resource.resource_id
          : undefined;
      const base = optionalId(values.base) ?? source.appBaseUrl;
      const linkResult =
        selectedResource && request.entry.window
          ? tryBuildEvidenceDeepLink(() =>
              buildEvidenceDeepLink(queryPath(base, engineId, selectedQueryId, 'entities'), {
                route: { engineId, queryId: selectedQueryId, tab: 'entities' },
                ...(request.entry.application.operator_ids.length
                  ? { selection: { operatorNodeIds: request.entry.application.operator_ids } }
                  : {}),
                entities: {
                  ...(request.entry.filter.entity_type_name
                    ? { entityType: request.entry.filter.entity_type_name }
                    : {}),
                  resourceId: selectedResource,
                  window: request.entry.window,
                  ...(request.entry.filter.min_usage_s !== null
                    ? { minUsageS: request.entry.filter.min_usage_s }
                    : {}),
                  sortDir: 'Desc',
                  pageSize: request.entry.page?.max ?? response.total,
                  page: request.entry.page?.page ?? 0,
                  ...(selectedEntity ? { selectedEntityId: selectedEntity } : {}),
                },
              })
            )
          : {};
      evidenceOutput(
        'entities',
        values,
        source,
        engineId,
        selectedQueryId,
        request,
        response,
        linkResult.deepLink,
        linkResult.limitation ? [linkResult.limitation] : []
      );
    });
  },
};

function timelineEntry(
  values: Values,
  resourceId: string | null,
  groupId: string | null,
  config: { start: number; end: number; num_bins: number }
): TimelineRequest<OperatorFilter> {
  const common = {
    long_entities_threshold_s: optionalId(values['long-entity-threshold'])
      ? numberValue(values, 'long-entity-threshold')
      : null,
    entity_filter: { entity_type_name: optionalId(values['fsm-type']) ?? null },
    config,
  };
  const operators = { operator_ids: ids(values.operator) };
  if (resourceId) {
    return { Resource: { resource_id: resourceId, ...common, application: operators } };
  }
  return {
    ResourceGroup: {
      resource_group_id: groupId!,
      resource_type_name: required(values, 'resource-type'),
      ...common,
      app_params: operators,
    },
  };
}

const timelineOptions = [
  ...selectionOptions,
  ...windowOptions,
  ...filterOptions,
  {
    name: 'bins',
    type: 'string',
    valueName: 'N',
    description: 'Timeline bin count (default: 1000).',
  },
  {
    name: 'long-entity-threshold',
    type: 'string',
    valueName: 'SECONDS',
    description: 'Fully include entities whose usages exceed this threshold.',
  },
  {
    name: 'request-file',
    type: 'string',
    valueName: 'PATH',
    description: 'Raw timeline request JSON; mutually exclusive with request flags.',
  },
  ...deepLinkOptions,
  jsonOption,
] satisfies readonly CliOptionDescriptor[];

function timelineDeepLink(
  values: Values,
  source: QuerySource,
  bundle: QueryBundle<EntityRef>,
  engineId: string,
  queryId: string,
  entries: readonly TimelineRequest<OperatorFilter>[],
  start: number,
  end: number
): { deepLink?: string; limitation?: string } {
  const targetIds = entries.map(entry =>
    'Resource' in entry ? entry.Resource.resource_id : entry.ResourceGroup.resource_group_id
  );
  const paths = resourcePaths(bundle.resource_tree);
  const expanded = [...new Set(targetIds.flatMap(id => paths.get(id) ?? [id]))];
  const fsmType =
    optionalId(values['fsm-type']) ??
    entries
      .map(entry =>
        'Resource' in entry
          ? entry.Resource.entity_filter.entity_type_name
          : entry.ResourceGroup.entity_filter.entity_type_name
      )
      .find((value): value is string => Boolean(value));
  const resourceType =
    optionalId(values['resource-type']) ??
    entries
      .map(entry => ('ResourceGroup' in entry ? entry.ResourceGroup.resource_type_name : undefined))
      .find((value): value is string => Boolean(value)) ??
    targetIds.map(id => bundle.entities.resources[id]?.type_name).find(Boolean) ??
    '';
  const operatorIds = [
    ...new Set([
      ...ids(values.operator),
      ...entries.flatMap(entry =>
        'Resource' in entry
          ? entry.Resource.application.operator_ids
          : entry.ResourceGroup.app_params.operator_ids
      ),
    ]),
  ];
  const selectedEntity = optionalId(values['selected-entity']);
  if (selectedEntity && targetIds.length !== 1) {
    throw new CliError('--selected-entity requires exactly one target resource.', 'usage');
  }
  if (selectedEntity) {
    expanded.push(`__long_entities_disclosure__${targetIds[0]}`);
  }
  const state: QueryEvidenceDeepLinkState = {
    route: { engineId, queryId, tab: 'timeline' },
    timeline: {
      zoomRange: { start, end },
      ...(selectedEntity ? { selectedEntityId: selectedEntity } : {}),
    },
    ...(operatorIds.length ? { selection: { operatorNodeIds: operatorIds } } : {}),
    resources: {
      expandedRowIds: expanded,
      ...(selectedEntity ? { pinnedRowIds: [targetIds[0]!] } : {}),
      ...(selectedEntity ? { showNestedChartRows: true } : {}),
      ...(resourceType ? { rootResourceType: resourceType } : {}),
      ...(resourceType && fsmType
        ? {
            resourceFilter: {
              resourceTypes: [resourceType],
              fsmTypes: [fsmType],
              showOthers: true,
            },
          }
        : {}),
      resourceTypeSelections: resourceType
        ? expanded
            .filter(id => !id.startsWith('__long_entities_disclosure__'))
            .map(rowId => ({ rowId, resourceType }))
        : [],
      fsmSelections: fsmType
        ? expanded
            .filter(id => !id.startsWith('__long_entities_disclosure__'))
            .map(rowId => ({ rowId, fsmType }))
        : [],
    },
  };
  const base = optionalId(values.base) ?? source.appBaseUrl;
  return tryBuildEvidenceDeepLink(() =>
    buildEvidenceDeepLink(queryPath(base, engineId, queryId, 'timeline'), state)
  );
}

function timelineConfig(values: Values): { start: number; end: number; num_bins: number } {
  const start = numberValue(values, 'start');
  const end = numberValue(values, 'end');
  if (end <= start) throw new CliError('--end must be greater than --start.', 'usage');
  return {
    start,
    end,
    num_bins: numberValue(values, 'bins', {
      defaultValue: 1000,
      integer: true,
      minimum: 1,
    }),
  };
}

function timelineParseOptions() {
  return {
    ...commonParseOptions(),
    start: { type: 'string' as const },
    end: { type: 'string' as const },
    resource: { type: 'string' as const, multiple: true },
    'resource-group': { type: 'string' as const, multiple: true },
    'resource-type': { type: 'string' as const },
    'fsm-type': { type: 'string' as const },
    operator: { type: 'string' as const, multiple: true },
    bins: { type: 'string' as const },
    'long-entity-threshold': { type: 'string' as const },
    'request-file': { type: 'string' as const },
    'selected-entity': { type: 'string' as const },
  };
}

const timelineRequestFlagNames = [
  'start',
  'end',
  'resource',
  'resource-group',
  'resource-type',
  'fsm-type',
  'operator',
  'bins',
  'long-entity-threshold',
] as const;

export const singleTimelineCommand: AskCommand = {
  id: 'single-timeline',
  explanation: 'Fetches a targeted resource or resource-group timeline.',
  usage: renderCommandUsage('single-timeline', timelineOptions),
  options: timelineOptions,
  outputSchema: 'schemas/raw-evidence-output.schema.json',
  promptsWhenOmitted: [],
  availableInLoop: false,
  async run(args) {
    const { values } = parseArgs({
      args,
      allowPositionals: false,
      options: timelineParseOptions(),
    });
    const queryId = required(values, 'query');
    required(values, 'engine');
    rejectRawRequestFlags(values, timelineRequestFlagNames);
    const fromFile = await rawRequest<SingleTimelineRequest<QueryFilter, OperatorFilter>>(values);
    const resources = ids(values.resource);
    const groups = ids(values['resource-group']);
    if (!fromFile && resources.length + groups.length !== 1) {
      throw missingSelection('single-timeline requires one --resource or --resource-group.');
    }
    const config = fromFile
      ? 'Resource' in fromFile.entry
        ? fromFile.entry.Resource.config
        : fromFile.entry.ResourceGroup.config
      : timelineConfig(values);
    const entry =
      fromFile?.entry ?? timelineEntry(values, resources[0] ?? null, groups[0] ?? null, config);
    const request: SingleTimelineRequest<QueryFilter, OperatorFilter> = fromFile ?? {
      entry,
      app_params: { query_id: queryId },
    };
    validateRequestQuery(request.app_params.query_id, queryId);
    await selected(values, async (source, engineId, selectedQueryId) => {
      const bundle = await source.api.fetchQueryBundle(engineId, selectedQueryId);
      const response = await source.api.fetchSingleTimeline(engineId, request, bundle.duration_s);
      const linkResult = timelineDeepLink(
        values,
        source,
        bundle,
        engineId,
        selectedQueryId,
        [request.entry],
        config.start,
        config.end
      );
      evidenceOutput(
        'single-timeline',
        values,
        source,
        engineId,
        selectedQueryId,
        request,
        response,
        linkResult.deepLink,
        [TIMELINE_LIMITATION, ...(linkResult.limitation ? [linkResult.limitation] : [])]
      );
    });
  },
};

export const bulkTimelinesCommand: AskCommand = {
  id: 'bulk-timelines',
  explanation: 'Fetches comparable timelines for multiple resources or resource groups.',
  usage: renderCommandUsage('bulk-timelines', timelineOptions),
  options: timelineOptions,
  outputSchema: 'schemas/raw-evidence-output.schema.json',
  promptsWhenOmitted: [],
  availableInLoop: false,
  async run(args) {
    const { values } = parseArgs({
      args,
      allowPositionals: false,
      options: timelineParseOptions(),
    });
    const queryId = required(values, 'query');
    required(values, 'engine');
    rejectRawRequestFlags(values, timelineRequestFlagNames);
    const fromFile = await rawRequest<BulkTimelineRequest<QueryFilter, OperatorFilter>>(values);
    const resources = ids(values.resource);
    const groups = ids(values['resource-group']);
    if (!fromFile && resources.length + groups.length === 0) {
      throw missingSelection('bulk-timelines requires --resource or --resource-group.');
    }
    const config = fromFile ? null : timelineConfig(values);
    const entries =
      fromFile?.entries ??
      Object.fromEntries([
        ...resources.map(id => [id, timelineEntry(values, id, null, config!)]),
        ...groups.map(id => [id, timelineEntry(values, null, id, config!)]),
      ]);
    const request: BulkTimelineRequest<QueryFilter, OperatorFilter> = fromFile ?? {
      entries,
      app_params: { query_id: queryId },
    };
    validateRequestQuery(request.app_params.query_id, queryId);
    const requestEntries = Object.values(request.entries);
    if (requestEntries.length === 0) {
      throw new CliError('bulk-timelines requires at least one timeline entry.', 'usage');
    }
    if (optionalId(values['selected-entity']) && requestEntries.length !== 1) {
      throw new CliError('--selected-entity requires exactly one target resource.', 'usage');
    }
    await selected(values, async (source, engineId, selectedQueryId) => {
      const [bundle, response] = await Promise.all([
        source.api.fetchQueryBundle(engineId, selectedQueryId),
        source.api.fetchBulkTimelines(engineId, request),
      ]);
      const requestConfigs = requestEntries.map(entry =>
        'Resource' in entry ? entry.Resource.config : entry.ResourceGroup.config
      );
      const linkResult = timelineDeepLink(
        values,
        source,
        bundle,
        engineId,
        selectedQueryId,
        requestEntries,
        Math.min(...requestConfigs.map(entry => entry.start)),
        Math.max(...requestConfigs.map(entry => entry.end))
      );
      evidenceOutput(
        'bulk-timelines',
        values,
        source,
        engineId,
        selectedQueryId,
        request,
        response,
        linkResult.deepLink,
        [TIMELINE_LIMITATION, ...(linkResult.limitation ? [linkResult.limitation] : [])]
      );
    });
  },
};

export const rawEvidenceCommands = [
  resourcesCommand,
  entitiesCommand,
  singleTimelineCommand,
  bulkTimelinesCommand,
] as const;
