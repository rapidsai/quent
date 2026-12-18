// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { SegmentedBar } from '@quent/components';
import { COLOR_REGISTRY_KEYS, useColorResolver } from '@quent/hooks';
import { formatDuration, type FiniteStateMachine } from '@quent/utils';

const percent = new Intl.NumberFormat(undefined, { style: 'percent', maximumFractionDigits: 1 });

export function EntityStatePreview({
  transitions,
  usageDuration,
  maxUsageDuration,
}: {
  transitions: FiniteStateMachine['transitions'];
  usageDuration: number;
  maxUsageDuration: number;
}) {
  const resolveColor = useColorResolver(COLOR_REGISTRY_KEYS.FSM_STATES);
  const durations = new Map<string, number>();
  let totalMs = 0;
  for (let i = 1; i < transitions.length; i++) {
    const previous = transitions[i - 1];
    const ms = (transitions[i].timestamp - previous.timestamp) * 1000;
    if (!Number.isFinite(ms) || ms <= 0) {
      continue;
    }
    totalMs += ms;
    durations.set(previous.name, (durations.get(previous.name) ?? 0) + ms);
  }

  const states = [...durations.entries()];
  const dominant = states.reduce<(typeof states)[number] | undefined>(
    (longest, state) => (!longest || state[1] > longest[1] ? state : longest),
    undefined
  );
  if (!dominant || !Number.isFinite(totalMs)) {
    return null;
  }

  return (
    <div role="group" aria-label="FSM state breakdown" className="mt-2">
      <SegmentedBar
        fillValue={Number.isFinite(usageDuration) ? Math.max(0, usageDuration) : 0}
        maxValue={Number.isFinite(maxUsageDuration) ? maxUsageDuration : 0}
        height={8}
        showLabels={false}
        trackClassName="rounded-full"
        segments={states.map(([name, ms]) => {
          const share = percent.format(ms / totalMs);
          const label = `${name}: ${formatDuration(ms)} (${share})`;
          return {
            id: name,
            value: ms,
            color: resolveColor(name),
            ariaLabel: label,
            tooltip: (
              <div className="rounded border bg-popover px-2 py-1 text-xs text-popover-foreground shadow-md">
                {label}
              </div>
            ),
          };
        })}
      />
      <div className="mt-1.5 inline-flex max-w-full items-baseline gap-1.5 rounded-sm bg-muted px-1.5 py-0.5 wrap-anywhere">
        <span
          aria-hidden="true"
          className="size-1.5 shrink-0 self-center rounded-full"
          style={{ backgroundColor: resolveColor(dominant[0]) }}
        />
        <span className="font-medium">{dominant[0]}</span>
        <span className="tabular-nums text-muted-foreground">
          {percent.format(dominant[1] / totalMs)}
        </span>
      </div>
    </div>
  );
}
