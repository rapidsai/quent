// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { Button, SelectField } from '@quent/components';
import { cn } from '@quent/utils';
import { X, type LucideIcon } from 'lucide-react';
import type { SummaryStatisticCard } from '@/features/view-state/viewState.schema';

type Aggregation = SummaryStatisticCard['aggregation'];

const aggregations = [
  { value: 'sum', label: 'Sum' },
  { value: 'min', label: 'Min' },
  { value: 'max', label: 'Max' },
  { value: 'mean', label: 'Mean' },
  { value: 'stdev', label: 'Std dev', title: 'Sample standard deviation' },
] satisfies { value: Aggregation; label: string; title?: string }[];

export function QuerySummaryMetricCard({
  label,
  value,
  icon: Icon,
  featured,
  aggregation,
  missingValue = 'Not recorded',
}: {
  label: string;
  value: string | null;
  icon: LucideIcon;
  featured?: boolean;
  aggregation?: {
    mode: Aggregation;
    onChange: (mode: Aggregation) => void;
    onRemove: () => void;
  };
  missingValue?: string;
}) {
  return (
    <div
      className={cn(
        'min-w-0 rounded-lg border bg-card p-3 @lg:p-4',
        aggregation && 'flex flex-wrap content-start gap-x-2 gap-y-1',
        featured && 'border-primary/40 bg-primary/8'
      )}
    >
      <dt className="flex min-w-0 flex-[1_1_5rem] items-start gap-2 text-xs font-medium text-muted-foreground">
        <span
          className={cn(
            'flex size-6 shrink-0 items-center justify-center rounded-sm bg-muted',
            featured && 'bg-primary/15 text-foreground'
          )}
        >
          <Icon aria-hidden="true" className="size-3.5" />
        </span>
        <span className="min-w-0 self-center wrap-anywhere">{label}</span>
      </dt>
      {aggregation && (
        <dd className="ml-auto flex max-w-full items-center gap-1 self-start">
          <SelectField
            ariaLabel={`Aggregation for ${label}`}
            options={aggregations}
            value={aggregation.mode}
            onValueChange={next => {
              const option = aggregations.find(({ value }) => value === next);
              if (option) {
                aggregation.onChange(option.value);
              }
            }}
            clearable={false}
            className="w-fit max-w-full"
            triggerClassName="h-6 gap-1 px-2"
          />
          <Button
            type="button"
            variant="ghost"
            size="icon-xs"
            className="shrink-0 text-muted-foreground"
            aria-label={`Remove ${label} card`}
            onClick={aggregation.onRemove}
          >
            <X aria-hidden="true" />
          </Button>
        </dd>
      )}
      <dd className="mt-2 min-w-0 basis-full wrap-anywhere text-xl leading-tight font-semibold tracking-tight tabular-nums @lg:text-2xl">
        {value ?? (
          <>
            <span aria-hidden="true" className="text-muted-foreground" title={missingValue}>
              —
            </span>
            <span className="sr-only">{missingValue}</span>
          </>
        )}
      </dd>
    </div>
  );
}
