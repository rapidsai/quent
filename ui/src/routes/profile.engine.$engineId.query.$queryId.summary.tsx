// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { createFileRoute } from '@tanstack/react-router';
import { QueryStatisticsRankings } from '@/components/QueryStatisticsRankings';
import { QuerySummaryMetrics } from '@/components/QuerySummaryMetrics';
import { Route as QueryRoute } from './profile.engine.$engineId.query.$queryId';

export const Route = createFileRoute('/profile/engine/$engineId/query/$queryId/summary')({
  component: SummaryTab,
});

function SummaryTab() {
  const params = Route.useParams();
  const { bundle } = QueryRoute.useLoaderData();

  return (
    <section aria-label="Query summary" className="@container space-y-5 p-4">
      <QuerySummaryMetrics bundle={bundle} />
      <QueryStatisticsRankings bundle={bundle} params={params} />
    </section>
  );
}
