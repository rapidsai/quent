// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useAtom } from 'jotai';
import { Button, OptionMultiSelect, SelectField } from '@quent/components';
import { Activity, ChartNoAxesColumn, Clock, Hourglass, Server, X } from 'lucide-react';
import {
  aggregateNumericValues,
  cn,
  formatDuration,
  formatStatWithQuantity,
  getAggregateValue,
  type QueryBundle,
  type QueryEntities,
} from '@quent/utils';
import type { OperatorStatisticLeader } from '@/lib/queryStatistics';
import { summaryStatisticCardsAtom } from '@/atoms/summaryStatistics';
import type { SummaryStatisticCard } from '@/features/view-state/viewState.schema';

type StatisticsBundle = Pick<QueryBundle, 'duration_s' | 'quantity_specs'> & {
  entities: Pick<QueryEntities, 'query' | 'workers'>;
};

const count = new Intl.NumberFormat();
const aggregations = [
  { value: 'sum', label: 'Sum' },
  { value: 'min', label: 'Min' },
  { value: 'max', label: 'Max' },
  { value: 'mean', label: 'Mean' },
  { value: 'stdev', label: 'Std dev', title: 'Sample standard deviation' },
] satisfies { value: SummaryStatisticCard['aggregation']; label: string; title?: string }[];
type Aggregation = SummaryStatisticCard['aggregation'];

function elapsed(start: number | null, end: number | null): string | null {
  if (start == null || end == null || start < 0) {
    return null;
  }
  const durationMs = (end - start) * 1000;
  return Number.isFinite(durationMs) && durationMs >= 0 ? formatDuration(durationMs) : null;
}

export function QuerySummaryMetrics({
  bundle,
  operatorStatistics,
}: {
  bundle: StatisticsBundle;
  operatorStatistics: readonly OperatorStatisticLeader[];
}) {
  const { duration_s, entities } = bundle;
  const { query, workers } = entities;
  const [selected, setSelected] = useAtom(summaryStatisticCardsAtom);
  const fixed = [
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
  ];
  const byKey = new Map(
    operatorStatistics.map(stat => {
      const spec = stat.quantity ? bundle.quantity_specs[stat.quantity] : undefined;
      const label = stat.quantity ? `${stat.label} (${spec?.symbol || stat.quantity})` : stat.label;
      return [stat.key, { stat, spec, label }] as const;
    })
  );
  const selectedIds = new Set(selected.filter(({ key }) => byKey.has(key)).map(({ key }) => key));
  const options = [...byKey].map(([value, { label }]) => ({ value, label }));
  const update = (key: string, mode?: Aggregation) =>
    setSelected(previous => {
      const available = previous.filter(card => byKey.has(card.key));
      if (mode !== undefined) {
        return available.map(card => (card.key === key ? { key, aggregation: mode } : card));
      }
      if (available.some(card => card.key === key)) {
        return available.filter(card => card.key !== key);
      }
      return byKey.has(key) ? [...available, { key, aggregation: 'sum' }] : available;
    });
  const custom = selected.flatMap(({ key, aggregation: mode }) => {
    const entry = byKey.get(key);
    if (!entry) {
      return [];
    }
    const { stat, spec, label } = entry;
    const aggregates = aggregateNumericValues(stat.samples.map(({ value }) => value));
    const value = aggregates && getAggregateValue(aggregates, mode);
    return [
      {
        key: `stat:${key}`,
        label,
        value:
          value !== null && (typeof value === 'bigint' || Number.isFinite(value))
            ? formatStatWithQuantity(value, stat.fieldName, spec)
            : null,
        icon: ChartNoAxesColumn,
        featured: false,
        mode,
        missingValue:
          mode === 'stdev' && stat.numericCount < 2
            ? 'Needs at least two samples'
            : 'Not available',
        onModeChange: (next: Aggregation) => update(key, next),
        onRemove: () => update(key),
      },
    ];
  });
  const rows = [
    {
      label: 'Query overview',
      layout: 'grid grid-cols-2 @lg:grid-cols-4',
      cards: fixed.map(card => ({
        ...card,
        key: card.label,
        mode: undefined,
        onModeChange: undefined,
        onRemove: undefined,
        missingValue: 'Not recorded',
      })),
    },
    {
      label: 'Selected operator statistics',
      cards: custom,
      layout: cn(
        'grid grid-cols-1 @md:grid-cols-2',
        custom.length === 3 && '@3xl:grid-cols-3',
        custom.length === 1 && '@5xl:grid-cols-4',
        custom.length >= 4 && '@3xl:grid-cols-3 @5xl:grid-cols-4'
      ),
    },
  ];

  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center justify-end gap-2">
        <span className="text-xs text-muted-foreground">Query-wide statistics</span>
        <OptionMultiSelect
          ariaLabel="Operator statistic cards"
          triggerText="Add operator statistics"
          options={options}
          selectedOptionIds={selectedIds}
          onToggleOption={update}
          onSelectAllOptions={() =>
            setSelected(previous => {
              const cards = new Map(
                previous.filter(card => byKey.has(card.key)).map(card => [card.key, card])
              );
              for (const key of byKey.keys()) {
                if (!cards.has(key)) {
                  cards.set(key, { key, aggregation: 'sum' });
                }
              }
              return [...cards.values()];
            })
          }
          onSelectNoOptions={() => setSelected([])}
          searchPlaceholder="Search operator statistics…"
          emptyMessage={
            options.length ? 'No matching statistics' : 'No numeric operator statistics recorded'
          }
          showSelectedBadges={false}
        />
      </div>
      {rows
        .filter(row => row.cards.length > 0)
        .map(({ label: rowLabel, cards, layout }) => (
          <dl aria-label={rowLabel} key={rowLabel} className={cn('gap-3', layout)}>
            {cards.map(
              ({
                key,
                label,
                value,
                icon: Icon,
                featured,
                mode,
                onModeChange,
                onRemove,
                missingValue,
              }) => (
                <div
                  key={key}
                  className={cn(
                    'min-w-0 rounded-lg border bg-card p-3 @lg:p-4',
                    mode && 'flex flex-wrap content-start gap-x-2 gap-y-1',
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
                  {mode && onModeChange && (
                    <dd className="ml-auto flex max-w-full items-center gap-1 self-start">
                      <SelectField
                        ariaLabel={`Aggregation for ${label}`}
                        options={aggregations}
                        value={mode}
                        onValueChange={next => {
                          const option = aggregations.find(({ value }) => value === next);
                          if (option) {
                            onModeChange(option.value);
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
                        onClick={onRemove}
                      >
                        <X aria-hidden="true" />
                      </Button>
                    </dd>
                  )}
                  <dd className="mt-2 min-w-0 basis-full wrap-anywhere text-xl leading-tight font-semibold tracking-tight tabular-nums @lg:text-2xl">
                    {value ?? (
                      <>
                        <span
                          aria-hidden="true"
                          className="text-muted-foreground"
                          title={missingValue}
                        >
                          —
                        </span>
                        <span className="sr-only">{missingValue}</span>
                      </>
                    )}
                  </dd>
                </div>
              )
            )}
          </dl>
        ))}
    </div>
  );
}
