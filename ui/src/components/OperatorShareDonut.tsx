// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useId, useMemo, useState } from 'react';
import { PositionedTooltip } from '@quent/components';
import { COLOR_REGISTRY_KEYS, useColorResolver } from '@quent/hooks';
import { operatorTypeShareBreakdown, type OperatorSample } from '@/lib/queryStatistics';

const percent = new Intl.NumberFormat(undefined, { style: 'percent', maximumFractionDigits: 1 });
const count = new Intl.NumberFormat();
const neutral = 'hsl(var(--muted-foreground))';

interface SliceHighlight {
  key: string;
  clientX: number;
  clientY: number;
}

export function OperatorShareDonut({
  title,
  samples,
  formatValue,
}: {
  title: string;
  samples: readonly OperatorSample[];
  formatValue: (value: number | bigint) => string;
}) {
  const titleId = useId();
  const [hovered, setHovered] = useState<SliceHighlight | null>(null);
  const [focused, setFocused] = useState<SliceHighlight | null>(null);
  const {
    total,
    slices: typeShares,
    signed,
  } = useMemo(() => operatorTypeShareBreakdown(samples), [samples]);
  const resolveColor = useColorResolver(COLOR_REGISTRY_KEYS.OPERATOR_TYPES);
  const slices = typeShares.map(({ type, value, share }) => {
    const formatted =
      typeof value === 'bigint' || Number.isFinite(value) ? formatValue(value).trim() : '—';
    return {
      key: type == null ? 'unknown' : `type:${type}`,
      label: `${type ?? 'Unknown type'}: ${formatted} (${percent.format(share)})`,
      width: share * 100,
      color: type == null ? neutral : resolveColor(type),
    };
  });

  const arcs = slices.reduce<Array<{ offset: number; width: number }>>((result, slice) => {
    const previous = result[result.length - 1];
    result.push({
      offset: previous ? previous.offset + previous.width : 0,
      width: slice.width,
    });
    return result;
  }, []);
  const highlight = hovered ?? focused;
  const highlightedSlice = slices.find(({ key }) => key === highlight?.key);

  return (
    <figure
      aria-labelledby={titleId}
      className="min-w-0 space-y-2 rounded-md border bg-muted/20 p-3"
    >
      <figcaption id={titleId} className="text-xs font-semibold wrap-anywhere">
        {title}
      </figcaption>
      {signed && (
        <p className="text-xs text-muted-foreground">Slices sum absolute values by type.</p>
      )}
      <div className="grid justify-items-center gap-2">
        <svg
          role={slices.length ? 'group' : undefined}
          aria-label={slices.length ? `${title} shares` : undefined}
          aria-hidden={!slices.length || undefined}
          viewBox="0 0 100 100"
          className="size-24"
        >
          <circle cx={50} cy={50} r={41} fill="none" stroke="hsl(var(--muted))" strokeWidth={14} />
          {slices.map(({ key, color, label }, index) => {
            const { offset, width } = arcs[index];
            const gap = slices.length === 1 ? 0 : Math.min(1, width / 4);
            const isHighlighted = key === highlightedSlice?.key;
            return (
              <circle
                key={key}
                role="img"
                aria-label={label}
                tabIndex={0}
                cx={50}
                cy={50}
                r={41}
                fill="none"
                stroke={color}
                strokeWidth={isHighlighted ? 17 : 14}
                opacity={highlightedSlice && !isHighlighted ? 0.45 : 1}
                pathLength={100}
                strokeDasharray={`${width - gap} ${100 - width + gap}`}
                strokeDashoffset={-offset}
                transform="rotate(-90 50 50)"
                className="pointer-events-auto outline-none motion-safe:transition-opacity"
                onPointerEnter={({ clientX, clientY }) => setHovered({ key, clientX, clientY })}
                onPointerMove={({ clientX, clientY }) => setHovered({ key, clientX, clientY })}
                onPointerLeave={() => setHovered(null)}
                onFocus={({ currentTarget }) => {
                  const { left, top, width } = currentTarget.getBoundingClientRect();
                  setFocused({ key, clientX: left + width / 2, clientY: top });
                }}
                onBlur={() => setFocused(null)}
                onKeyDown={event => {
                  if (event.key === 'Escape') {
                    setHovered(null);
                    setFocused(null);
                  }
                }}
              />
            );
          })}
        </svg>
        {slices.length === 0 && (
          <p className="text-xs text-muted-foreground">
            {samples.length ? 'No nonzero values to plot.' : 'No values recorded.'}
          </p>
        )}
      </div>
      {highlight && highlightedSlice && (
        <PositionedTooltip clientX={highlight.clientX} clientY={highlight.clientY}>
          <div
            role="tooltip"
            className="rounded border bg-popover px-2 py-1 text-xs text-popover-foreground shadow-md"
          >
            {highlightedSlice.label}
          </div>
        </PositionedTooltip>
      )}
      {slices.length > 0 && (
        <p className="border-t pt-2 text-xs text-muted-foreground tabular-nums">
          {count.format(samples.length)} {samples.length === 1 ? 'operator' : 'operators'} reporting
          {(typeof total === 'bigint' || Number.isFinite(total)) &&
            ` · ${signed ? 'Magnitude total' : 'Total'} ${formatValue(total)}`}
        </p>
      )}
    </figure>
  );
}
