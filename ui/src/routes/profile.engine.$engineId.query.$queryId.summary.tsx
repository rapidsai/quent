// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useMemo } from 'react';
import { createFileRoute } from '@tanstack/react-router';
import { thinScrollbarClass } from '@quent/components';
import { cn } from '@quent/utils';
import { QueryStatisticsRankings } from '@/components/QueryStatisticsRankings';
import { QuerySummaryMetrics } from '@/components/QuerySummaryMetrics';
import { rankOperatorStatistics, selectSummaryOperators } from '@/lib/queryStatistics';
import { Route as QueryRoute } from './profile.engine.$engineId.query.$queryId';

export const Route = createFileRoute('/profile/engine/$engineId/query/$queryId/summary')({
  component: SummaryTab,
});

function SummaryTab() {
  const params = Route.useParams();
  const bundle = QueryRoute.useLoaderData();
  const { entities } = bundle;
  const queryWideRanks = useMemo(
    () => rankOperatorStatistics(selectSummaryOperators(entities, new Set())),
    [entities]
  );

  return (
    <section
      aria-label="Query summary"
      className={cn(
        '@container grid h-full min-h-0 grid-rows-[auto_minmax(0,1fr)] gap-5 overflow-y-auto p-4',
        thinScrollbarClass
      )}
    >
      <QuerySummaryMetrics bundle={bundle} operatorStatistics={queryWideRanks.leaders} />
      <QueryStatisticsRankings bundle={bundle} params={params} queryWideRanks={queryWideRanks} />
    </section>
  );
}
