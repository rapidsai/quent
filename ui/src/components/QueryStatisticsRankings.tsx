// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useId, useMemo, type ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { entityListQueryOptions } from '@quent/client';
import { ThinScroll } from '@quent/components';
import { COLOR_REGISTRY_KEYS, useColorResolver, useSelectedOperatorIds } from '@quent/hooks';
import { ArrowUpRight } from 'lucide-react';
import {
  formatDuration,
  formatStatWithQuantity,
  operatorLocationDescription,
  type QueryBundle,
} from '@quent/utils';
import { encodeViewState } from '@/features/view-state/viewState.codec';
import { rankOperatorStatistics } from '@/lib/queryStatistics';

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
}: {
  title: string;
  description: string;
  children: ReactNode;
}) {
  const titleId = useId();
  return (
    <section
      aria-labelledby={titleId}
      className="row-span-2 grid min-w-0 grid-rows-subgrid gap-y-0 overflow-hidden rounded-lg border bg-card"
    >
      <div className="min-h-20 space-y-1 border-b bg-muted/35 px-4 py-3">
        <h2 id={titleId} className="text-sm font-semibold">
          {title}
        </h2>
        <p className="text-xs text-muted-foreground">{description}</p>
      </div>
      <ThinScroll
        role="group"
        aria-label={`${title} results`}
        tabIndex={0}
        className="h-[clamp(14rem,38dvh,21rem)] min-w-0 focus-visible:ring-1 focus-visible:ring-ring focus-visible:ring-inset"
      >
        {children}
      </ThinScroll>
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
}: {
  params: QueryParams;
  duration: number;
  operatorIds: string[];
}) {
  const hasWindow = Number.isFinite(duration) && duration > 0;
  const resolveEntityColor = useColorResolver(COLOR_REGISTRY_KEYS.FSM_TYPES);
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
  const rows = useMemo(
    () =>
      (entities.isPlaceholderData ? [] : (entities.data?.items ?? [])).map(item => {
        const encoded = encodeViewState({
          route: { ...params, tab: 'entities' },
          ...(operatorIds.length && { selection: { operatorNodeIds: operatorIds } }),
          entities: { sortDir: 'Desc', selectedEntityId: item.entity.id },
        });
        return { ...item, search: encoded.ok ? { s: encoded.value } : {} };
      }),
    [entities.data, entities.isPlaceholderData, operatorIds, params]
  );

  return (
    <RankingCard
      title="Longest-running entities"
      description="Longest single resource use. Bars compare with the top entity."
    >
      {rows.length > 0 ? (
        <ol className="divide-y text-xs">
          {rows.map(({ entity, usage_duration_s, search }, index) => (
            <RankingItem
              key={entity.id}
              rank={index + 1}
              label={
                <Link
                  to={ENTITIES_ROUTE}
                  params={params}
                  search={search}
                  className="focus-ring inline-flex items-baseline gap-1 rounded-sm underline decoration-muted-foreground/50 underline-offset-2 hover:decoration-current"
                >
                  <span>{entity.instance_name || entity.id}</span>
                  <ArrowUpRight
                    aria-hidden="true"
                    className="size-3 shrink-0 self-center text-muted-foreground"
                  />
                </Link>
              }
              detail={entity.type_name}
              value={formatDuration(usage_duration_s * 1000)}
              bar={{
                amount: usage_duration_s,
                max: rows[0].usage_duration_s,
                color: resolveEntityColor(entity.type_name),
              }}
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
}: {
  bundle: QueryBundle;
  params: QueryParams;
}) {
  const { operators, plans, workers } = bundle.entities;
  const selectedOperatorIds = useSelectedOperatorIds();
  const operatorIds = useMemo(() => [...selectedOperatorIds].sort(), [selectedOperatorIds]);
  const resolveOperatorColor = useColorResolver(COLOR_REGISTRY_KEYS.OPERATOR_TYPES);
  const { typeTimes, leaders } = useMemo(() => {
    const queryOperators = Object.values(operators);
    return rankOperatorStatistics(
      selectedOperatorIds.size
        ? queryOperators.filter(operator => selectedOperatorIds.has(operator.id))
        : queryOperators
    );
  }, [operators, selectedOperatorIds]);

  return (
    <div className="grid gap-3 @2xl:grid-cols-2 @5xl:grid-cols-3">
      <RankingCard
        title="Active time by operator type"
        description="Sum of recorded spans, which can overlap. Bars compare with the top type."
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
      <EntityRanking params={params} duration={bundle.duration_s} operatorIds={operatorIds} />
      <RankingCard
        title="Top operator per statistic"
        description="Highest value, plus a breakdown across operators reporting each field and unit."
      >
        {leaders.length > 0 ? (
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
