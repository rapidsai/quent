// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { createFileRoute } from '@tanstack/react-router';
import { PerspectiveOperatorTable } from '@/components/operator-table/PerspectiveOperatorTable';
import { Route as QueryRoute } from './profile.engine.$engineId.query.$queryId';

export const Route = createFileRoute('/profile/engine/$engineId/query/$queryId/operators')({
  component: OperatorsTab,
});

function OperatorsTab() {
  const { engineId, queryId } = Route.useParams();
  const queryBundle = QueryRoute.useLoaderData();
  return (
    <div className="h-full pt-2">
      <PerspectiveOperatorTable engineId={engineId} queryId={queryId} queryBundle={queryBundle} />
    </div>
  );
}
