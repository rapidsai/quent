// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useId, useMemo, useState, type ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { entityListQueryOptions } from '@quent/client';
import { Button, Popover, PopoverContent, PopoverTrigger, ThinScroll } from '@quent/components';
import { COLOR_REGISTRY_KEYS, useColorResolver, useSelectedOperatorIds } from '@quent/hooks';
import { useAtomValue } from 'jotai';
import { ArrowUpRight, Info } from 'lucide-react';
import {
  cn,
  formatDuration,
  formatStatWithQuantity,
  operatorLocationDescription,
  type QueryBundle,
} from '@quent/utils';
import { summaryStatisticCardsAtom } from '@/atoms/summaryStatistics';
import { encodeViewState } from '@/features/view-state/viewState.codec';
import { MAX_STORED_STATE_LENGTH } from '@/features/view-state/viewState.schema';
import {
  type getQueryWideRanks,
  rankOperatorStatistics,
  selectSummaryOperators,
} from '@/lib/queryStatistics';
import { EntityStatePreview } from './entities-table/EntityStatePreview';
import { OperatorShareDonut } from './OperatorShareDonut';

declare module '@tanstack/react-router' {
  interface HistoryState {
    // Keep extra cards in-app when they cannot fit in the shareable entity URL.
    entitySummaryState?: string;
  }
}

const ENTITIES_ROUTE = '/profile/engine/$engineId/query/$queryId/entities';
const TOP_ENTITIES = 5;
const countFormatter = new Intl.NumberFormat();

interface QueryParams {
  engineId: string;
  queryId: string;
}

function RankingCard({
  title,
  description,
  children,
  className,
  controls,
}: {
  title: string;
  description: string;
  children: ReactNode;
  className?: string;
  controls?: ReactNode;
}) {
  const titleId = useId();
  const descriptionId = useId();
  return (
    <section
      aria-labelledby={titleId}
      className={cn(
        'row-span-2 grid min-h-0 min-w-0 grid-rows-subgrid gap-y-0 overflow-hidden rounded-lg border bg-card',
        className
      )}
    >
      <div className="flex min-h-12 flex-wrap items-center justify-between gap-x-3 gap-y-1 border-b bg-muted/35 px-4 py-2">
        <div className="flex min-w-0 items-center gap-1.5">
          <h2 id={titleId} className="text-sm font-semibold">
            {title}
          </h2>
          <Popover key={title}>
            <PopoverTrigger asChild>
              <Button
                type="button"
                variant="ghost"
                size="icon-xs"
                className="shrink-0 text-muted-foreground"
                aria-label={`About ${title}`}
              >
                <Info aria-hidden="true" />
              </Button>
            </PopoverTrigger>
            <PopoverContent
              aria-labelledby={titleId}
              aria-describedby={descriptionId}
              className="w-64 p-3 text-xs"
            >
              <p id={descriptionId}>{description}</p>
            </PopoverContent>
          </Popover>
        </div>
      </div>
      <div className="flex min-h-0 min-w-0 flex-col">
        {controls}
        <ThinScroll
          key={title}
          role="group"
          aria-label={`${title} results`}
          tabIndex={0}
          className="min-h-0 min-w-0 flex-1 focus-visible:ring-1 focus-visible:ring-ring focus-visible:ring-inset"
        >
          {children}
        </ThinScroll>
      </div>
    </section>
  );
}

function RankingItem({
  rank,
  label,
  detail,
  value,
  bar,
  breakdown,
}: {
  rank?: number;
  label: ReactNode;
  detail?: ReactNode;
  value: string;
  bar?: { amount: number; max: number; color: string };
  breakdown?: ReactNode;
}) {
  const barWidth =
    bar && Number.isFinite(bar.amount) && Number.isFinite(bar.max) && bar.max > 0
      ? Math.max(0, Math.min(100, (bar.amount / bar.max) * 100))
      : 0;

  return (
    <li className="flex gap-3 px-4 py-3">
      {rank !== undefined && (
        <span
          aria-hidden="true"
          className="w-5 shrink-0 text-right text-muted-foreground tabular-nums"
        >
          {rank}
        </span>
      )}
      <div className="min-w-0 flex-1">
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0 wrap-anywhere">
            <div className="font-medium">{label}</div>
            {detail && <div className="mt-0.5 text-muted-foreground">{detail}</div>}
          </div>
          <span className="max-w-[45%] shrink-0 text-right font-semibold wrap-anywhere tabular-nums">
            {value}
          </span>
        </div>
        {bar && (
          <div aria-hidden="true" className="mt-2 h-1.5 overflow-hidden rounded-full bg-muted">
            <div
              className="h-full rounded-full"
              style={{ width: `${barWidth}%`, backgroundColor: bar.color }}
            />
          </div>
        )}
        {breakdown}
      </div>
    </li>
  );
}

function RankingMessage({ children }: { children: ReactNode }) {
  return <p className="px-4 py-3 text-xs text-muted-foreground">{children}</p>;
}

function StatisticBreakdown({
  minimum,
  average,
  reports,
}: {
  minimum: string;
  average: string;
  reports: number;
}) {
  const entries = [
    ['Minimum', minimum],
    ['Average', average],
    ['Reported by', countFormatter.format(reports)],
  ];
  return (
    <dl className="mt-2 grid grid-cols-3 gap-2 rounded-sm bg-muted/50 px-2 py-1.5">
      {entries.map(([label, value]) => (
        <div key={label} className="min-w-0 wrap-anywhere">
          <dt className="text-muted-foreground">{label}</dt>
          <dd className="font-medium tabular-nums">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

function EntityRanking({
  params,
  duration,
  operatorIds,
  statisticKeys,
}: {
  params: QueryParams;
  duration: number;
  operatorIds: string[];
  statisticKeys: ReadonlySet<string>;
}) {
  const hasWindow = Number.isFinite(duration) && duration > 0;
  const statistics = useAtomValue(summaryStatisticCardsAtom);
  const entities = useQuery(
    entityListQueryOptions(
      {
        ...params,
        operatorIds,
        window: { start: 0, end: duration },
        sortKey: 'UsageDuration',
        sortDir: 'Desc',
        maxItems: TOP_ENTITIES,
      },
      { enabled: hasWindow }
    )
  );
  const rows = useMemo(() => {
    const available = statistics.filter(({ key }) => statisticKeys.has(key));
    const selection = operatorIds.length ? { operatorNodeIds: operatorIds } : undefined;
    return (entities.isPlaceholderData ? [] : (entities.data?.items ?? [])).map(item => {
      const target = {
        route: { ...params, tab: 'entities' as const },
        entities: { sortDir: 'Desc', selectedEntityId: item.entity.id },
      } satisfies Parameters<typeof encodeViewState>[0];
      const withSelection = { ...target, selection };
      let encoded = encodeViewState({
        ...withSelection,
        ...(available.length && { summary: { statistics: available } }),
      });
      let entitySummaryState: string | undefined;
      if (!encoded.ok && available.length > 0) {
        const storedSummary = encodeViewState(
          { route: target.route, summary: { statistics: available } },
          { maxEncodedLength: MAX_STORED_STATE_LENGTH }
        );
        entitySummaryState = storedSummary.ok ? storedSummary.value : undefined;
        encoded = encodeViewState(withSelection);
      }
      if (!encoded.ok && selection) {
        encoded = encodeViewState(target);
      }
      return { ...item, search: encoded.ok ? { s: encoded.value } : {}, entitySummaryState };
    });
  }, [entities.data, entities.isPlaceholderData, operatorIds, params, statistics, statisticKeys]);

  return (
    <RankingCard
      title="Longest-running entities"
      description="Bar length compares each entity’s longest single resource use with the top entity. Colors show the share of measured time spent in each state."
    >
      {rows.length > 0 ? (
        <ol className="divide-y text-xs">
          {rows.map(({ entity, usage_duration_s, search, entitySummaryState }, index) => (
            <RankingItem
              key={entity.id}
              rank={index + 1}
              label={
                <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                  <Link
                    to={ENTITIES_ROUTE}
                    params={params}
                    search={search}
                    state={{ entitySummaryState }}
                    className="focus-ring inline-flex min-w-0 items-baseline gap-1 rounded-sm underline decoration-muted-foreground/50 underline-offset-2 hover:decoration-current"
                  >
                    <span>{entity.instance_name || entity.id}</span>
                    <ArrowUpRight
                      aria-hidden="true"
                      className="size-3 shrink-0 self-center text-muted-foreground"
                    />
                  </Link>
                  <span className="rounded-sm bg-muted px-1.5 py-0.5 text-muted-foreground">
                    {entity.type_name}
                  </span>
                </div>
              }
              value={formatDuration(usage_duration_s * 1000)}
              breakdown={
                <EntityStatePreview
                  transitions={entity.transitions}
                  usageDuration={usage_duration_s}
                  maxUsageDuration={rows[0].usage_duration_s}
                />
              }
            />
          ))}
        </ol>
      ) : (
        <RankingMessage>
          {entities.isError
            ? 'Could not load entities.'
            : hasWindow && (entities.isPending || entities.isPlaceholderData)
              ? 'Loading entities…'
              : 'No entities recorded in this trace.'}
        </RankingMessage>
      )}
    </RankingCard>
  );
}

export function QueryStatisticsRankings({
  bundle,
  params,
  queryWideRanks,
}: {
  bundle: QueryBundle;
  params: QueryParams;
  queryWideRanks: ReturnType<typeof getQueryWideRanks>;
}) {
  const { operators, plans, workers } = bundle.entities;
  const [operatorView, setOperatorView] = useState<'shares' | 'leaders'>('shares');
  const selectedOperatorIds = useSelectedOperatorIds();
  const operatorIds = useMemo(() => [...selectedOperatorIds].sort(), [selectedOperatorIds]);
  const resolveOperatorColor = useColorResolver(COLOR_REGISTRY_KEYS.OPERATOR_TYPES);
  const { typeTimes, operatorTimes, leaders } = useMemo(
    () =>
      selectedOperatorIds.size
        ? rankOperatorStatistics(selectSummaryOperators({ operators, plans }, selectedOperatorIds))
        : queryWideRanks,
    [operators, plans, queryWideRanks, selectedOperatorIds]
  );

  return (
    <div className="grid min-h-0 auto-rows-[auto_minmax(16rem,1fr)] gap-3 @2xl:grid-cols-2 @5xl:grid-cols-3">
      <RankingCard
        title="Active time by operator type"
        description="Sum of recorded spans, which can overlap. Bars compare with the top type. Logical operators are excluded when their physical operators are included."
      >
        {typeTimes.length > 0 ? (
          <ol className="divide-y text-xs">
            {typeTimes.map(({ type, seconds, operators: count }, index) => (
              <RankingItem
                key={type}
                rank={index + 1}
                label={type}
                detail={`${count} ${count === 1 ? 'operator' : 'operators'} with active spans`}
                value={formatDuration(seconds * 1000)}
                bar={{
                  amount: seconds,
                  max: typeTimes[0].seconds,
                  color: resolveOperatorColor(type),
                }}
              />
            ))}
          </ol>
        ) : (
          <RankingMessage>No operator active spans recorded.</RankingMessage>
        )}
      </RankingCard>
      <EntityRanking
        params={params}
        duration={bundle.duration_s}
        operatorIds={operatorIds}
        statisticKeys={queryWideRanks.statisticKeys}
      />
      <RankingCard
        title={
          operatorView === 'shares' ? 'Statistics by operator type' : 'Top operator per statistic'
        }
        description={
          operatorView === 'shares'
            ? 'Each slice combines the reported values from operators of the same type. Logical operators are excluded when their physical operators are included.'
            : 'Highest value, plus a breakdown across operators reporting each field and unit. Logical operators are excluded when their physical operators are included.'
        }
        className="@2xl:col-span-2 @5xl:col-span-1"
        controls={
          <div
            role="group"
            aria-label="Operator breakdown view"
            className="flex shrink-0 flex-wrap justify-center gap-1 border-b px-3 py-2"
          >
            <Button
              type="button"
              variant={operatorView === 'shares' ? 'secondary' : 'ghost'}
              size="xs"
              aria-pressed={operatorView === 'shares'}
              onClick={() => setOperatorView('shares')}
            >
              By operator type
            </Button>
            <Button
              type="button"
              variant={operatorView === 'leaders' ? 'secondary' : 'ghost'}
              size="xs"
              aria-pressed={operatorView === 'leaders'}
              onClick={() => setOperatorView('leaders')}
            >
              Top per statistic
            </Button>
          </div>
        }
      >
        {operatorView === 'shares' ? (
          <div className="@container p-3">
            <div className="grid items-start gap-2 @xl:grid-cols-2">
              {[
                {
                  key: 'active-time',
                  title: 'Active time',
                  samples: operatorTimes,
                  formatValue: (value: number | bigint) => formatDuration(Number(value) * 1000),
                },
                ...leaders.map(({ key, label, fieldName, quantity, samples }) => {
                  const spec = quantity ? bundle.quantity_specs[quantity] : undefined;
                  return {
                    key: `stat:${key}`,
                    title: quantity ? `${label} (${spec?.symbol || quantity})` : label,
                    samples,
                    formatValue: (value: number | bigint) =>
                      formatStatWithQuantity(value, fieldName, spec),
                  };
                }),
              ]
                .map(chart => ({
                  chart,
                  singleType:
                    new Set(
                      chart.samples.map(({ operator }) => operator.operator_type_name ?? null)
                    ).size === 1,
                }))
                .sort((a, b) => Number(a.singleType) - Number(b.singleType))
                .map(({ chart: { key, title, samples, formatValue } }) => (
                  <OperatorShareDonut
                    key={key}
                    title={title}
                    samples={samples}
                    formatValue={formatValue}
                  />
                ))}
            </div>
          </div>
        ) : leaders.length > 0 ? (
          <ul className="divide-y text-xs">
            {leaders.map(
              ({
                key,
                label,
                fieldName,
                quantity,
                value,
                operator,
                tied,
                minimum,
                mean,
                numericCount,
              }) => {
                const name = operator.instance_name ?? operator.operator_type_name ?? operator.id;
                const location = operatorLocationDescription(operator, plans, workers);
                const spec = quantity ? bundle.quantity_specs[quantity] : undefined;
                return (
                  <RankingItem
                    key={key}
                    label={quantity && !spec ? `${label} (${quantity})` : label}
                    detail={
                      <>
                        <div className="flex items-baseline gap-1.5">
                          <span
                            aria-hidden="true"
                            className="size-2 shrink-0 self-center rounded-full bg-muted-foreground"
                            style={{
                              backgroundColor: operator.operator_type_name
                                ? resolveOperatorColor(operator.operator_type_name)
                                : undefined,
                            }}
                          />
                          <span>
                            {name}
                            {tied > 0 && ` · +${tied} tied`}
                          </span>
                        </div>
                        {location && <div className="mt-0.5">{location}</div>}
                      </>
                    }
                    value={formatStatWithQuantity(value, fieldName, spec)}
                    breakdown={
                      <StatisticBreakdown
                        minimum={formatStatWithQuantity(minimum, fieldName, spec)}
                        average={
                          Number.isFinite(mean)
                            ? formatStatWithQuantity(mean, fieldName, spec)
                            : '—'
                        }
                        reports={numericCount}
                      />
                    }
                  />
                );
              }
            )}
          </ul>
        ) : (
          <RankingMessage>No numeric operator statistics recorded.</RankingMessage>
        )}
      </RankingCard>
    </div>
  );
}
