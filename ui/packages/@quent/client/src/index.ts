// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

// Constants
export { DEFAULT_STALE_TIME } from './constants';
export { getApiBaseUrl, setApiBaseUrl } from './config';
export { createHttpApiClient, getApiClient, setApiClient } from './api';
export type { ApiClient } from './client';
export {
  BrowserAnalyzerError,
  browserAnalyzerErrorReply,
  createBrowserAnalyzerClient,
  createBrowserAnalyzerWorker,
} from './browserAnalyzer';
export type {
  BrowserAnalyzerClientOptions,
  BrowserAnalyzerErrorCode,
  BrowserAnalyzerErrorReply,
  BrowserAnalyzerOperation,
  BrowserAnalyzerWorkerMessage,
  BrowserAnalyzerWorkerReply,
  BrowserAnalyzerWorkerRequest,
} from './browserAnalyzer';

// Fetch functions
export {
  fetchQueryBundle,
  fetchOperatorTable,
  fetchListEngines,
  fetchListQueries,
  fetchSingleTimeline,
  fetchBulkTimelines,
  fetchDataFlow,
  fetchEntityList,
  fetchEngineContexts,
  fetchNvtxCatalog,
  fetchNvtxViewport,
} from './api';

// queryOptions factories
export { queryBundleQueryOptions } from './queryBundle';
export { operatorTableQueryOptions } from './operatorTable';
export { enginesQueryOptions } from './engines';
export { queriesQueryOptions } from './queries';
export { singleTimelineQueryOptions } from './timeline';
export { bulkTimelineQueryOptions } from './bulkTimelines';
export { dataFlowQueryOptions } from './dataFlow';
export { entitiesQueryOptions, entityListQueryOptions } from './entityList';
export {
  canonicalizeNvtxRequest,
  canonicalizeNvtxSelections,
  engineContextsQueryOptions,
  firstNvtxCatalog,
  nvtxCatalogQueryOptions,
  nvtxViewportQueryOptions,
  selectAllNvtxDomains,
} from './nvtx';
export type { NvtxCategoryFilter } from './nvtx';

// Hooks
export { useQueryBundle } from './queryBundle';
export { useOperatorTable } from './operatorTable';
export { useEngines } from './engines';
export { useQueries } from './queries';
export { useTimeline } from './timeline';
export { useEntities } from './entityList';
export { useDataFlow } from './dataFlow';
export { useEntityList } from './entityList';
export { useEngineContexts, useNvtxCatalog, useNvtxStream, useNvtxViewport } from './nvtx';
