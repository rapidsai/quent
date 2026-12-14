// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { Activity, Boxes, Clock, Hourglass, Server, Workflow } from 'lucide-react';
import { cn, formatDuration, type QueryBundle, type QueryEntities } from '@quent/utils';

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

export function QuerySummaryMetrics({ bundle }: { bundle: StatisticsBundle }) {
  const { duration_s, entities } = bundle;
  const { query, workers, operators, resources } = entities;
  const statistics = [
    { label: 'Trace duration', value: elapsed(0, duration_s), icon: Clock, featured: true },
    {
      label: 'Planning time',
      value: elapsed(query.planning_s, query.executing_s),
      icon: Hourglass,
    },
    {
      label: 'Execution time',
      value: elapsed(query.executing_s, query.completed_s),
      icon: Activity,
    },
    { label: 'Workers', value: count.format(Object.keys(workers).length), icon: Server },
    { label: 'Operators', value: count.format(Object.keys(operators).length), icon: Workflow },
    { label: 'Resources', value: count.format(Object.keys(resources).length), icon: Boxes },
  ];

  return (
    <dl className="grid grid-cols-2 gap-3 @lg:grid-cols-3 @5xl:grid-cols-6">
      {statistics.map(({ label, value, icon: Icon, featured }) => (
        <div
          key={label}
          className={cn(
            'min-w-0 rounded-lg border bg-card p-3 @lg:p-4',
            featured && 'border-primary/40 bg-primary/8'
          )}
        >
          <dt className="flex items-center gap-2 text-xs font-medium text-muted-foreground">
            <span
              className={cn(
                'flex size-6 shrink-0 items-center justify-center rounded-sm bg-muted',
                featured && 'bg-primary/15 text-foreground'
              )}
            >
              <Icon aria-hidden="true" className="size-3.5" />
            </span>
            {label}
          </dt>
          <dd className="mt-2 wrap-anywhere text-xl leading-tight font-semibold tracking-tight tabular-nums @lg:text-2xl">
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
  );
}
