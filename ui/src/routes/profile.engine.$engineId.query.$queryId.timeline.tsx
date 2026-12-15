// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { createFileRoute } from '@tanstack/react-router';
import { QueryResourceTree } from '@/components/timeline-tree';
import { Route as QueryRoute } from './profile.engine.$engineId.query.$queryId';
import { useViewState } from '@/features/view-state';
import { useQuerySchema } from '@/contexts/QuerySchemaContext';
import { QuerySchemaGate } from '@/contexts/QuerySchemaGate';
import { useQuerySchemaWarning } from '@/hooks/useQuerySchemaWarning';

export const Route = createFileRoute('/profile/engine/$engineId/query/$queryId/timeline')({
  component: TimelineTab,
});

function TimelineTab() {
  const { engineId } = Route.useParams();
  const queryBundle = QueryRoute.useLoaderData();
  const viewState = useViewState();
  const { error, resourceErrors } = useQuerySchema();
  useQuerySchemaWarning(
    queryBundle,
    'resourceUnits',
    resourceErrors.size > 0 ||
      (error !== null && Object.keys(queryBundle.entities.resources).length > 0)
  );
  return (
    <div className="flex min-w-0 w-full h-full min-h-[200px] pt-2">
      <QuerySchemaGate label="Loading schema…">
        <QueryResourceTree
          engineId={engineId}
          queryBundle={queryBundle}
          initialZoomRange={viewState?.initialZoomRange ?? undefined}
          seedRootExpanded={viewState?.initialExpandedResourceIds === null}
        />
      </QuerySchemaGate>
    </div>
  );
}
