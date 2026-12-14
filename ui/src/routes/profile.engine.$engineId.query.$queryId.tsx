// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useMemo, useState } from 'react';
import { createFileRoute, Link, Outlet } from '@tanstack/react-router';
import { queryBundleQueryOptions } from '@quent/client';
import { LoadingOverlay, tabTriggerClassName } from '@quent/components';
import { queryClient } from '@/lib/queryClient';
import { RouteError } from '@/components/RouteError';
import { TabActionSlotsContext, type TabActionSlots } from '@/components/TabActionSlots';
import { validateViewStateSearch } from '@/features/view-state';

export const Route = createFileRoute('/profile/engine/$engineId/query/$queryId')({
  component: QueryLayout,
  errorComponent: RouteError,
  pendingComponent: () => (
    <div className="relative h-full min-h-[calc(100vh-4rem)]">
      <LoadingOverlay label="Loading query…" />
    </div>
  ),
  pendingMs: 200,
  pendingMinMs: 300,
  validateSearch: validateViewStateSearch,
  loader: ({ params }) => {
    const { engineId, queryId } = params;
    return queryClient.ensureQueryData(queryBundleQueryOptions({ engineId, queryId }));
  },
});

const tabClass = tabTriggerClassName();

function QueryLayout() {
  const { engineId, queryId } = Route.useParams();
  const [leftSlot, setLeftSlot] = useState<HTMLElement | null>(null);
  const [rightSlot, setRightSlot] = useState<HTMLElement | null>(null);
  const slots = useMemo<TabActionSlots>(() => ({ leftSlot, rightSlot }), [leftSlot, rightSlot]);
  return (
    <TabActionSlotsContext.Provider value={slots}>
      <div className="flex min-w-0 flex-col h-full w-full">
        <div className="shrink-0 border-b">
          <div className="grid h-9 w-full grid-cols-[1fr_auto_1fr] items-center gap-2 px-3 py-1 text-xs text-muted-foreground">
            <div ref={setLeftSlot} className="flex min-w-0 items-center gap-1.5" />
            <nav aria-label="Query views" className="flex items-center justify-center">
              <Link
                to="/profile/engine/$engineId/query/$queryId/summary"
                params={{ engineId, queryId }}
                className={tabClass}
              >
                Summary
              </Link>
              <Link
                to="/profile/engine/$engineId/query/$queryId/timeline"
                params={{ engineId, queryId }}
                className={tabClass}
              >
                Timeline
              </Link>
              <Link
                to="/profile/engine/$engineId/query/$queryId/operators"
                params={{ engineId, queryId }}
                className={tabClass}
              >
                Operators
              </Link>
              <Link
                to="/profile/engine/$engineId/query/$queryId/entities"
                params={{ engineId, queryId }}
                className={tabClass}
              >
                Entities
              </Link>
            </nav>
            <div ref={setRightSlot} className="flex items-center justify-end gap-2" />
          </div>
        </div>
        <div className="min-w-0 flex-1 min-h-0">
          <Outlet />
        </div>
      </div>
    </TabActionSlotsContext.Provider>
  );
}
