// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { createHttpApiClient, type ApiClient } from '@quent/client';
import {
  parseJsonWithBigInt,
  type Engine,
  type EngineListResponse,
  type Query,
  type QueryListResponse,
} from '@quent/utils';
import type { DiscoveryApi, SelectFromList } from './askSelection';
import type { CliOptionDescriptor } from './askCommand.types';
import { isNonInteractive } from './cliContext';
import { missingSelection } from './cliErrors';
import { inputWithInk } from './inkSelectorRunner';
import { launchQuentOpenDbRuns, stopQuentOpenDbRuns, type QuentOpenDbHandle } from './quentOpenDb';

export type QuerySourceApi = DiscoveryApi &
  Pick<ApiClient, 'fetchBulkTimelines' | 'fetchEntityList' | 'fetchSingleTimeline'>;

export interface QuerySource {
  id: string;
  label: string;
  appBaseUrl: string;
  api: QuerySourceApi;
}

export type QuerySourceCliValue = string | string[] | boolean | undefined;
export type QuerySourceCliValues = Record<string, QuerySourceCliValue>;
export type InputText = (
  prompt: string,
  placeholder?: string,
  signal?: AbortSignal
) => Promise<string>;

export const querySourceOptions = {
  'api-base': { type: 'string' as const },
  db: { type: 'boolean' as const },
  'db-api-base-url': { type: 'string' as const },
  'db-run': { type: 'string' as const, multiple: true },
  'db-token': { type: 'string' as const },
  'db-trust': { type: 'string' as const, multiple: true },
  'db-trust-all': { type: 'boolean' as const },
};

export const querySourceOptionDescriptors: readonly CliOptionDescriptor[] = [
  {
    name: 'api-base',
    type: 'string',
    valueName: 'URL',
    description: 'Local Quent REST API; adds local alongside database runs.',
  },
  {
    name: 'db',
    type: 'boolean',
    description: 'Prompt for database run IDs; unavailable in non-interactive mode.',
  },
  {
    name: 'db-run',
    type: 'string',
    valueName: 'RUN',
    multiple: true,
    description: 'Database run to add.',
  },
  {
    name: 'db-api-base-url',
    type: 'string',
    valueName: 'URL',
    description: 'Benchmarking API used to resolve database runs.',
  },
  {
    name: 'db-token',
    type: 'string',
    valueName: 'TOKEN',
    sensitive: true,
    description: 'Benchmarking API bearer token; prefer QUENT_OPEN_TOKEN.',
  },
  {
    name: 'db-trust',
    type: 'string',
    valueName: 'REMOTE',
    multiple: true,
    description: 'Git remote trusted by quent-open.',
  },
  {
    name: 'db-trust-all',
    type: 'boolean',
    description: 'Trust every source opened from the database.',
  },
];

export function optionalId(value: QuerySourceCliValue): string | undefined {
  return typeof value === 'string' && value.trim() !== '' ? value.trim() : undefined;
}

export function ids(value: QuerySourceCliValue): string[] {
  if (Array.isArray(value)) {
    return value.map(item => item.trim()).filter(Boolean);
  }
  const id = optionalId(value);
  return id ? [id] : [];
}

export async function inputDatabaseRunIds(
  prompt: string,
  placeholder?: string,
  signal?: AbortSignal
): Promise<string> {
  if (!process.stdin.isTTY || !process.stderr.isTTY) {
    throw new Error('Database run selection requires an interactive terminal; pass --db-run.');
  }
  return inputWithInk(prompt, placeholder, signal);
}

export async function resolveDatabaseRunIds(
  values: QuerySourceCliValues,
  inputText: InputText = inputDatabaseRunIds,
  signal?: AbortSignal
): Promise<string[]> {
  const explicit = ids(values['db-run']);
  if (explicit.length > 0) {
    return [...new Set(explicit)];
  }
  if (!values.db) {
    return [];
  }
  if (isNonInteractive()) {
    throw missingSelection('Database run selection requires explicit --db-run values.');
  }
  const entered = await inputText(
    'Enter database run IDs',
    'comma-separated, e.g. 6647, 6650',
    signal
  );
  const runs = entered
    .split(',')
    .map(run => run.trim())
    .filter(Boolean);
  if (runs.length === 0) {
    throw new Error('Enter at least one database run ID.');
  }
  return [...new Set(runs)];
}

type CatalogResponse<T> = {
  items: T[];
  initial_group_by_attribute: string | null;
};

function normalizeCatalogResponse<T>(value: unknown, name: string): CatalogResponse<T> {
  if (Array.isArray(value)) {
    return { items: value as T[], initial_group_by_attribute: null };
  }
  if (value && typeof value === 'object' && Array.isArray(Reflect.get(value, 'items'))) {
    return value as CatalogResponse<T>;
  }
  throw new Error(`The Quent API returned an invalid ${name} catalog.`);
}

function parseApiText<T>(text: string, response: Response): T {
  try {
    return parseJsonWithBigInt<T>(text);
  } catch {
    throw new Error(
      `Quent API endpoint ${response.url || '(unknown)'} returned a non-JSON response.`
    );
  }
}

async function parseApiResponse<T>(response: Response): Promise<T> {
  if (!response.ok) {
    throw new Error(`API Error: ${response.status} ${response.statusText}`);
  }
  return parseApiText<T>(await response.text(), response);
}

export function createHttpQuerySourceApi(baseUrl: string, signal?: AbortSignal): QuerySourceApi {
  const normalizedBaseUrl = baseUrl.replace(/\/+$/u, '');
  const client = createHttpApiClient(normalizedBaseUrl);
  const get = (path: string) => fetch(`${normalizedBaseUrl}${path}`, { signal });
  return {
    fetchListEngines: async (): Promise<EngineListResponse> =>
      normalizeCatalogResponse<Engine>(
        await parseApiResponse<unknown>(await get('/engines?with_metadata=true')),
        'engine'
      ),
    fetchListQueries: async (engineId: string): Promise<QueryListResponse> => {
      const encodedEngineId = encodeURIComponent(engineId);
      const response = await get(`/engines/${encodedEngineId}/queries`);
      if (response.ok) {
        const text = await response.text();
        if (!text.trimStart().startsWith('<')) {
          return normalizeCatalogResponse<Query>(parseApiText<unknown>(text, response), 'query');
        }
      } else if (response.status !== 404) {
        throw new Error(`API Error: ${response.status} ${response.statusText}`);
      }
      const groups = normalizeCatalogResponse<{ id: string }>(
        await parseApiResponse<unknown>(await get(`/engines/${encodedEngineId}/query-groups`)),
        'query group'
      );
      const groupedQueries = await Promise.all(
        groups.items.map(async group =>
          normalizeCatalogResponse<Query>(
            await parseApiResponse<unknown>(
              await get(
                `/engines/${encodedEngineId}/query_group/${encodeURIComponent(group.id)}/queries`
              )
            ),
            'query'
          )
        )
      );
      return {
        items: groupedQueries.flatMap(group => group.items),
        initial_group_by_attribute: null,
      };
    },
    fetchQueryBundle: async (engineId: string, queryId: string) =>
      parseApiResponse(
        await get(`/engines/${encodeURIComponent(engineId)}/query/${encodeURIComponent(queryId)}`)
      ),
    fetchBulkTimelines: client.fetchBulkTimelines,
    fetchEntityList: client.fetchEntityList,
    fetchSingleTimeline: client.fetchSingleTimeline,
  };
}

function viewerIdSlug(label: string): string {
  const withoutCount = label.replace(/\s+[—-]\s+\d+\s+context\(s\)\s*$/u, '');
  const slug = withoutCount
    .toLowerCase()
    .replace(/[^a-z0-9]+/gu, '-')
    .replace(/^-+|-+$/gu, '');
  return slug || 'viewer';
}

export function formatQuerySourceHeading(source: Pick<QuerySource, 'id' | 'label'>): string {
  return source.label === source.id ? source.label : `${source.label} [${source.id}]`;
}

function appBaseFromApiBase(apiBaseUrl: string): string {
  return apiBaseUrl.replace(/\/+$/u, '').replace(/\/api$/u, '');
}

export function databaseQuerySources(
  handles: readonly QuentOpenDbHandle[],
  createApi: typeof createHttpQuerySourceApi = createHttpQuerySourceApi,
  signal?: AbortSignal
): QuerySource[] {
  const usedIds = new Set<string>();
  const uniqueId = (baseId: string): string => {
    if (!usedIds.has(baseId)) {
      usedIds.add(baseId);
      return baseId;
    }
    let suffix = 2;
    while (usedIds.has(`${baseId}-${suffix}`)) {
      suffix += 1;
    }
    const disambiguated = `${baseId}-${suffix}`;
    usedIds.add(disambiguated);
    return disambiguated;
  };
  return handles.flatMap(handle =>
    handle.viewers.map(viewer => ({
      id: uniqueId(
        handle.viewers.length === 1 ? handle.run : `${handle.run}#${viewerIdSlug(viewer.label)}`
      ),
      label:
        handle.viewers.length === 1 ? `db ${handle.run}` : `db ${handle.run} · ${viewer.label}`,
      appBaseUrl: appBaseFromApiBase(viewer.apiBaseUrl),
      api: createApi(viewer.apiBaseUrl, signal),
    }))
  );
}

export function findQuerySource<T extends { id: string }>(sources: readonly T[], id: string): T {
  const source = sources.find(candidate => candidate.id === id);
  if (!source) {
    throw new Error(
      `Unknown query source "${id}". Available sources: ${sources.map(candidate => candidate.id).join(', ')}.`
    );
  }
  return source;
}

export async function selectQuerySource(
  sources: readonly QuerySource[],
  requestedId: string | undefined,
  select: SelectFromList,
  prompt = 'Select a query source',
  signal?: AbortSignal
): Promise<QuerySource> {
  if (requestedId) {
    return findQuerySource(sources, requestedId);
  }
  if (sources.length === 1) {
    return sources[0]!;
  }
  if (sources.length === 0) {
    throw new Error('No query sources are available.');
  }
  const choices = sources.map(source => ({ value: source.id, label: source.label }));
  const sourceId = await (signal ? select(prompt, choices, signal) : select(prompt, choices));
  return findQuerySource(sources, sourceId);
}

export interface QuerySourceSession {
  sources: QuerySource[];
  databaseMode: boolean;
  signal: AbortSignal;
}

export interface QuerySourceRuntime {
  createApi?: typeof createHttpQuerySourceApi;
  launch: typeof launchQuentOpenDbRuns;
  stop: typeof stopQuentOpenDbRuns;
}

const defaultRuntime: QuerySourceRuntime = {
  launch: launchQuentOpenDbRuns,
  stop: stopQuentOpenDbRuns,
};

interface ReusableQuerySourceState {
  abortController: AbortController;
  handles: QuentOpenDbHandle[];
  interrupted: boolean;
  runtime?: QuerySourceRuntime;
  session?: QuerySourceSession;
  stopPromise?: Promise<void>;
}

let reusableState: ReusableQuerySourceState | undefined;

function stopReusableState(state: ReusableQuerySourceState): Promise<void> {
  if (!state.runtime) {
    return Promise.resolve();
  }
  state.stopPromise ??= state.runtime.stop(state.handles);
  return state.stopPromise;
}

export async function withReusableQuerySources<T>(run: () => Promise<T>): Promise<T> {
  if (reusableState) {
    throw new Error('A reusable query source session is already active.');
  }
  const state: ReusableQuerySourceState = {
    abortController: new AbortController(),
    handles: [],
    interrupted: false,
  };
  const stopOnSignal = (signal: NodeJS.Signals, exitCode: number) => {
    if (state.interrupted) {
      return;
    }
    state.interrupted = true;
    process.exitCode = exitCode;
    state.abortController.abort();
    if (state.session || state.handles.length > 0) {
      const terminate = () => {
        removeSignalHandlers();
        process.kill(process.pid, signal);
      };
      void stopReusableState(state).then(terminate, terminate);
    }
  };
  const onInterrupt = () => stopOnSignal('SIGINT', 130);
  const onTerminate = () => stopOnSignal('SIGTERM', 143);
  const onHangup = () => stopOnSignal('SIGHUP', 129);
  const removeSignalHandlers = () => {
    process.removeListener('SIGINT', onInterrupt);
    process.removeListener('SIGTERM', onTerminate);
    process.removeListener('SIGHUP', onHangup);
  };
  reusableState = state;
  process.on('SIGINT', onInterrupt);
  process.on('SIGTERM', onTerminate);
  process.on('SIGHUP', onHangup);
  try {
    return await run();
  } finally {
    try {
      await stopReusableState(state);
    } finally {
      removeSignalHandlers();
      reusableState = undefined;
    }
  }
}

function requestedSourceOptionFlags(values: QuerySourceCliValues): string[] {
  const flags: string[] = [];
  if (optionalId(values['api-base'])) flags.push('--api-base');
  if (values.db) flags.push('--db');
  if (optionalId(values['db-api-base-url'])) flags.push('--db-api-base-url');
  if (ids(values['db-run']).length > 0) flags.push('--db-run');
  if (optionalId(values['db-token'])) flags.push('--db-token');
  if (ids(values['db-trust']).length > 0) flags.push('--db-trust');
  if (values['db-trust-all']) flags.push('--db-trust-all');
  return flags;
}

export async function withQuerySources<T>(
  values: QuerySourceCliValues,
  inputText: InputText,
  run: (session: QuerySourceSession) => Promise<T>,
  runtime: QuerySourceRuntime = defaultRuntime
): Promise<T | undefined> {
  if (reusableState?.interrupted) {
    return undefined;
  }
  if (reusableState?.session) {
    const overridden = requestedSourceOptionFlags(values);
    if (overridden.length > 0) {
      throw new Error(
        `Cannot pass ${overridden.join(', ')} inside an active session; configure sources when starting the session and select one with --source.`
      );
    }
    return run(reusableState.session);
  }
  const configuredLocalApiBase =
    optionalId(values['api-base']) ?? optionalId(process.env.QUENT_API_BASE_URL);
  const apiBase = (configuredLocalApiBase ?? 'http://localhost:8080/api').replace(/\/+$/u, '');
  const abortController = reusableState?.abortController ?? new AbortController();
  const databaseRuns = await resolveDatabaseRunIds(values, inputText, abortController.signal);
  const databaseMode = Boolean(values.db) || databaseRuns.length > 0;
  const includeLocal = !databaseMode || configuredLocalApiBase !== undefined;

  let handles: QuentOpenDbHandle[] = [];
  let interrupted = false;
  let stopPromise: Promise<void> | undefined;
  const stopHandles = () => (stopPromise ??= runtime.stop(handles));
  const stopOnSignal = (signal: NodeJS.Signals, exitCode: number) => {
    if (interrupted) {
      return;
    }
    interrupted = true;
    process.exitCode = exitCode;
    abortController.abort(new DOMException(`Interrupted by ${signal}.`, 'AbortError'));
    if (handles.length > 0) {
      // The teardown path awaits the same promise and reports failures.
      void stopHandles().catch(() => {});
    }
  };
  const onInterrupt = () => stopOnSignal('SIGINT', 130);
  const onTerminate = () => stopOnSignal('SIGTERM', 143);
  const onHangup = () => stopOnSignal('SIGHUP', 129);
  if (reusableState) {
    reusableState.runtime = runtime;
  } else if (databaseMode) {
    process.on('SIGINT', onInterrupt);
    process.on('SIGTERM', onTerminate);
    process.on('SIGHUP', onHangup);
  }
  try {
    if (databaseMode) {
      handles = await runtime.launch(databaseRuns, {
        apiBaseUrl: optionalId(values['db-api-base-url']),
        interactive: Boolean(
          !isNonInteractive() && !values.json && process.stdin.isTTY && process.stderr.isTTY
        ),
        token: optionalId(values['db-token']),
        trust: ids(values['db-trust']),
        trustAll: Boolean(values['db-trust-all']),
        signal: abortController.signal,
      });
    }
    if (reusableState) {
      reusableState.handles = handles;
    }
    if (interrupted || reusableState?.interrupted) {
      return undefined;
    }
    abortController.signal.throwIfAborted();
    const createApi = runtime.createApi ?? createHttpQuerySourceApi;
    const sources: QuerySource[] = [
      ...(includeLocal
        ? [
            {
              id: 'local',
              label: 'local',
              appBaseUrl: appBaseFromApiBase(apiBase),
              api: createApi(apiBase, abortController.signal),
            },
          ]
        : []),
      ...databaseQuerySources(handles, createApi, abortController.signal),
    ];
    const session = { sources, databaseMode, signal: abortController.signal };
    if (reusableState) {
      reusableState.session = session;
    }
    return await run(session);
  } catch (error) {
    if (!abortController.signal.aborted) {
      throw error;
    }
    return undefined;
  } finally {
    if (databaseMode && !reusableState) {
      try {
        await stopHandles();
      } finally {
        process.removeListener('SIGINT', onInterrupt);
        process.removeListener('SIGTERM', onTerminate);
        process.removeListener('SIGHUP', onHangup);
      }
    }
  }
}
