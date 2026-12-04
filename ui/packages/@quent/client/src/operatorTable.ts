// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { queryOptions, useQuery } from '@tanstack/react-query';
import { fetchOperatorTable } from './api';
import { DEFAULT_STALE_TIME } from './constants';

interface OperatorTableParams {
  engineId: string;
  queryId: string;
}

export const operatorTableQueryOptions = ({ engineId, queryId }: OperatorTableParams) =>
  queryOptions({
    queryKey: ['operatorTable', engineId, queryId],
    queryFn: () => fetchOperatorTable(engineId, queryId),
    staleTime: DEFAULT_STALE_TIME,
    retry: 2,
  });

export const useOperatorTable = (params: OperatorTableParams) =>
  useQuery(operatorTableQueryOptions(params));
