// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { ChevronRight } from 'lucide-react';
import { useMemo, useState, type ReactNode } from 'react';
import { formatDuration, type QueryBundle, type QueryEntities } from '@quent/utils';

type StatisticsBundle = Pick<QueryBundle, 'duration_s'> & {
  entities: Pick<QueryEntities, 'query' | 'workers' | 'operators' | 'resources'>;
};

const count = new Intl.NumberFormat();

function elapsed(start: number | null, end: number | null): string | null {
  if (start == null || end == null || start < 0) {
    return null;
  }
  const durationMs = (end - start) * 1000;
  return Number.isFinite(durationMs) && durationMs >= 0 ? formatDuration(durationMs) : null;
}

export function QueryStatisticsRow({
  bundle,
  children,
}: {
  bundle: StatisticsBundle;
  children?: ReactNode;
}) {
  const [expanded, setExpanded] = useState(false);
  const { duration_s, entities } = bundle;
  const { query, workers, operators, resources } = entities;
  const traceDuration = elapsed(0, duration_s);
  const inventory = useMemo(
    () => [
      { label: 'Workers', value: count.format(Object.keys(workers).length) },
      { label: 'Operators', value: count.format(Object.keys(operators).length) },
      { label: 'Resources', value: count.format(Object.keys(resources).length) },
    ],
    [workers, operators, resources]
  );
  const statistics = [
    { label: 'Trace duration', value: traceDuration },
    { label: 'Planning time', value: elapsed(query.planning_s, query.executing_s) },
    { label: 'Execution time', value: elapsed(query.executing_s, query.completed_s) },
    ...inventory,
  ];

  return (
    <details
      className="group shrink-0 border-b bg-background"
      onToggle={event => setExpanded(event.currentTarget.open)}
    >
      <summary className="focus-ring flex min-h-10 cursor-pointer list-none items-center gap-2 px-4 text-xs hover:bg-muted/40 sm:px-6 lg:px-8 [&::-webkit-details-marker]:hidden">
        <ChevronRight
          aria-hidden="true"
          className="size-3.5 text-muted-foreground group-open:rotate-90"
        />
        <span className="font-medium">Query statistics</span>
        {traceDuration !== null && (
          <span className="ml-auto tabular-nums text-muted-foreground group-open:hidden">
            {traceDuration} trace
          </span>
        )}
      </summary>
      <div
        role="region"
        aria-label="Query statistics details"
        tabIndex={expanded ? 0 : undefined}
        className="focus-ring max-h-[50dvh] space-y-2 overflow-y-auto px-4 pb-3 sm:px-6 lg:px-8"
      >
        <dl className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-6">
          {statistics.map(({ label, value }) => (
            <div key={label} className="min-w-0 rounded-md border bg-card px-3 py-2">
              <dt className="text-xs text-muted-foreground">{label}</dt>
              <dd className="wrap-break-word text-base font-semibold tabular-nums">
                {value ?? (
                  <>
                    <span aria-hidden="true" className="text-muted-foreground">
                      —
                    </span>
                    <span className="sr-only">Not recorded</span>
                  </>
                )}
              </dd>
            </div>
          ))}
        </dl>
        {expanded && children}
      </div>
    </details>
  );
}
