// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useMemo, type ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { entityListQueryOptions } from '@quent/client';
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
  return (
    <section className="min-w-0 rounded-md border bg-card">
      <div className="border-b px-3 py-2">
        <h2 className="text-sm font-semibold">{title}</h2>
        <p className="text-xs text-muted-foreground">{description}</p>
      </div>
      {children}
    </section>
  );
}

function RankingItem({
  label,
  detail,
  value,
}: {
  label: ReactNode;
  detail?: string;
  value: string;
}) {
  return (
    <li className="flex items-start justify-between gap-3 px-3 py-1.5">
      <div className="min-w-0 wrap-anywhere">
        <div className="font-medium">{label}</div>
        {detail && <div className="text-muted-foreground">{detail}</div>}
      </div>
      <span className="max-w-[45%] shrink-0 text-right wrap-anywhere tabular-nums">{value}</span>
    </li>
  );
}

function RankingMessage({ children }: { children: ReactNode }) {
  return <p className="px-3 py-2 text-xs text-muted-foreground">{children}</p>;
}

function EntityRanking({ params, duration }: { params: QueryParams; duration: number }) {
  const hasWindow = Number.isFinite(duration) && duration > 0;
  const entities = useQuery(
    entityListQueryOptions(
      {
        ...params,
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
          entities: { sortDir: 'Desc', selectedEntityId: item.entity.id },
        });
        return { ...item, search: encoded.ok ? { s: encoded.value } : {} };
      }),
    [entities.data, entities.isPlaceholderData, params]
  );

  return (
    <RankingCard title="Longest-running entities" description="By longest single resource use.">
      {rows.length > 0 ? (
        <ol className="divide-y text-xs">
          {rows.map(({ entity, usage_duration_s, search }) => (
            <RankingItem
              key={entity.id}
              label={
                <Link
                  to={ENTITIES_ROUTE}
                  params={params}
                  search={search}
                  className="focus-ring rounded-sm text-primary underline underline-offset-2"
                >
                  {entity.instance_name || entity.id}
                </Link>
              }
              detail={entity.type_name}
              value={formatDuration(usage_duration_s * 1000)}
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
  const { typeTimes, leaders } = useMemo(
    () => rankOperatorStatistics(Object.values(operators)),
    [operators]
  );

  return (
    <div className="grid items-start gap-2 lg:grid-cols-3">
      <RankingCard
        title="Active time by operator type"
        description="Sum of recorded spans; spans can overlap."
      >
        {typeTimes.length > 0 ? (
          <ol className="divide-y text-xs">
            {typeTimes.map(({ type, seconds, operators: count }) => (
              <RankingItem
                key={type}
                label={type}
                detail={`${count} ${count === 1 ? 'operator' : 'operators'} with active spans`}
                value={formatDuration(seconds * 1000)}
              />
            ))}
          </ol>
        ) : (
          <RankingMessage>No operator active spans recorded.</RankingMessage>
        )}
      </RankingCard>
      <EntityRanking params={params} duration={bundle.duration_s} />
      <RankingCard
        title="Top operator per statistic"
        description="Highest recorded numeric value for each field and unit."
      >
        {leaders.length > 0 ? (
          <ul className="divide-y text-xs">
            {leaders.map(({ key, label, fieldName, quantity, value, operator, tied }) => {
              const name = operator.instance_name ?? operator.operator_type_name ?? operator.id;
              const location = operatorLocationDescription(operator, plans, workers);
              const spec = quantity ? bundle.quantity_specs[quantity] : undefined;
              return (
                <RankingItem
                  key={key}
                  label={quantity && !spec ? `${label} (${quantity})` : label}
                  detail={[name, location, tied > 0 ? `+${tied} tied` : null]
                    .filter(Boolean)
                    .join(' · ')}
                  value={formatStatWithQuantity(value, fieldName, spec)}
                />
              );
            })}
          </ul>
        ) : (
          <RankingMessage>No numeric operator statistics recorded.</RankingMessage>
        )}
      </RankingCard>
    </div>
  );
}
