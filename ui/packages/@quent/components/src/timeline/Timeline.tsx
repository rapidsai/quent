// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useEffect, useMemo, useRef } from 'react';
import { EChartsReactCore } from '../lib/echartsReactCore';
import { echarts } from '../lib/echarts';
import type { EChartsOption } from '../lib/echarts';
import type { LineSeriesOption } from 'echarts/charts';
import type { EChartsInstance } from 'echarts-for-react';
import { withOpacity } from '@quent/utils';
import type { TimelineSeriesEntry } from './types';
import {
  CHART_GROUP,
  TimelineSeries,
  TimelineMark,
  TIMELINE_SPACING,
  TIMELINE_X_AXIS_ANIMATION,
} from './types';
import {
  DIMMED_OPACITY,
  MARK_AREA_BORDER_OPACITY,
  MARK_AREA_FILL_OPACITY,
  MARK_LABEL_TEXT_COLOR,
  ROLLUP_TIMELINE_COLOR_DARK,
  ROLLUP_TIMELINE_COLOR_LIGHT,
  TIMELINE_MONO_FONT,
  useTimelineEchartsTheme,
} from './timelineEchartsTheme';
import { useVisibleMaxValue } from './useVisibleMaxValue';
import { useChartConnect } from '../lib/useChartConnect';
import { useMinZoomSpanPct } from '../lib/useMinZoomSpanPct';
import { useTimelineWheelNavigation } from '../lib/useTimelineWheelNavigation';
import { Opts } from 'echarts-for-react/lib/types';
import { TimelinePointerArea } from './TimelinePointerArea';

/**
 * Pointer position over the chart, expressed in coordinates the parent can
 * use to drive a tooltip outside the chart.
 */
export interface TimelineHoverPosition {
  dataIndex: number;
  timestampMs: number;
  clientX: number;
  clientY: number;
}

/** Stacked-area timeline chart backed by ECharts, with zoom sync and optional tooltip. */
export function Timeline({
  durationSeconds,
  series,
  timestamps,
  showTooltip = true,
  marks,
  isDark,
  yAxisLabel,
  onHoverChange,
  onReady,
}: {
  /** Full query duration — used to set xAxis range so dataZoom percentages align across all connected charts */
  durationSeconds: number;
  series: TimelineSeries;
  timestamps: number[];
  showTooltip?: boolean;
  /** Annotation marks rendered as mark areas on the first series */
  marks?: TimelineMark[];
  /** Whether dark mode is active. Passed explicitly to decouple from ThemeContext. */
  isDark: boolean;
  /** Label describing the Y axis metric (e.g. capacity name). */
  yAxisLabel?: string | null;
  /** Pointer-state callback. */
  onHoverChange?: (position: TimelineHoverPosition | null) => void;
  /** Called when the underlying ECharts instance is ready or recreated. */
  onReady?: (instance: EChartsInstance) => void;
}) {
  const { themeName, textColor, labelBackgroundColor } = useTimelineEchartsTheme(isDark);
  const maxMarkCountRef = useRef(0);

  const seriesOptions = useMemo(() => {
    const sortedEntries = Object.entries(series).sort((a, b) => a[0].localeCompare(b[0]));
    const rollupTimelineColor = isDark ? ROLLUP_TIMELINE_COLOR_DARK : ROLLUP_TIMELINE_COLOR_LIGHT;

    const allSeries: LineSeriesOption[] = sortedEntries.map(([name, seriesData]) => {
      const isOverlay = seriesData.isOverlay ?? false;
      const isDimmed = seriesData.isDimmed ?? false;
      // When an operator is selected, collapse all non-overlay states to a
      // single neutral gray so the operator overlay reads as the figure and
      // everything else recedes as a monotone background.
      const renderColor = isDimmed ? rollupTimelineColor : seriesData.color;

      const data = seriesData.values.map((value, index) => [timestamps[index], value]);
      const lastStart = timestamps[data.length - 1];
      const lastValue = seriesData.values[seriesData.values.length - 1];
      if (lastStart !== undefined && lastValue !== undefined) {
        // Keep the last bin visible through its right edge.
        data.push([lastStart + seriesData.binDuration * 1_000, lastValue]);
      }

      return {
        name,
        type: 'line',
        stack: isOverlay ? `overlay-total` : 'total',
        step: 'end',
        symbol: 'none',
        hoverAnimation: false,
        showSymbol: false,
        ...TIMELINE_X_AXIS_ANIMATION,
        cursor: 'default',
        data,
        lineStyle: { width: 0 },
        itemStyle: { color: renderColor },
        areaStyle: {
          color: renderColor,
          opacity: isDimmed ? DIMMED_OPACITY : 1,
        },
        z: isOverlay ? 5 : 2,
        sampling: 'lttb',
        emphasis: {
          disabled: true,
          focus: 'none',
        },
      };
    });

    const markCount = marks?.length ?? 0;
    // Keep the highest mark count we've seen, so the chart always renders the
    // same number of series and doesn't flicker when marks are added/removed.
    /* oxlint-disable react-hooks/refs */
    maxMarkCountRef.current = Math.max(maxMarkCountRef.current, markCount);

    for (let i = 0; i < maxMarkCountRef.current; i++) {
      /* oxlint-enable react-hooks/refs */
      const m = marks?.[i];
      if (m) {
        const stateColor = m.color;
        const dimmed = m.isDimmed ?? false;
        allSeries.push({
          name: `__mark_${i}`,
          type: 'line',
          step: 'middle',
          data: [
            [m.xStart, 0],
            {
              value: [m.xStart, 1],
              label: {
                show: !dimmed,
                formatter: () =>
                  `${m.label}\n${m.stateName}${m.operatorName ? `\n${m.operatorName}` : ''}`,
                position: [0, -2.5],
                fontSize: 9,
                fontWeight: 500,
                color: MARK_LABEL_TEXT_COLOR,
                backgroundColor: withOpacity(stateColor, 0.85),
                borderRadius: 1,
                padding: [1, 2],
              },
            },
            [m.xEnd, 1],
            [m.xEnd, 0],
          ],
          zlevel: 1,
          label: { show: false },
          symbolSize: 0,
          lineStyle: {
            width: 1,
            color: withOpacity(stateColor, dimmed ? DIMMED_OPACITY : MARK_AREA_BORDER_OPACITY),
          },
          areaStyle: {
            color: withOpacity(stateColor, dimmed ? DIMMED_OPACITY : MARK_AREA_FILL_OPACITY),
            opacity: 1,
          },
          tooltip: { show: false },
          silent: true,
          animation: false,
          yAxisIndex: 1,
        });
      } else {
        allSeries.push({
          name: `__mark_${i}`,
          type: 'line',
          data: [],
          zlevel: 1,
          symbolSize: 0,
          lineStyle: { width: 0 },
          areaStyle: { opacity: 0 },
          tooltip: { show: false },
          silent: true,
          animation: false,
          yAxisIndex: 1,
        });
      }
    }

    return allSeries;
  }, [series, timestamps, marks, isDark]);

  const formatAxisValue = useMemo(() => {
    const firstEntry: TimelineSeriesEntry | undefined = Object.values(series)[0];
    return (v: number) => firstEntry?.formatter(Math.ceil(v), 0) ?? String(Math.ceil(v));
  }, [series]);

  const maxValue = useVisibleMaxValue(series, timestamps);

  const yAxisOptions = useMemo(
    () => [
      {
        type: 'value',
        min: 0,
        // Adds a 10% padding to the top of the bars
        max: (value: { max: number }) => value.max * 1.1 || 1,
        splitNumber: 1,
        show: true,
        axisLabel: { show: false },
      },
      {
        type: 'value',
        show: false,
        min: 0,
        max: 1,
        gridIndex: 0,
      },
    ],
    []
  );

  const xAxisOptions = useMemo(
    () => ({
      boundaryGap: [0, 0] as [number, number],
      type: 'value',
      animation: false,
      show: true,
      min: 0,
      max: durationSeconds * 1_000,
      axisLine: { onZero: true },
      axisLabel: { show: false },
      axisPointer: { show: false },
    }),
    [durationSeconds]
  );

  const gridOptions = useMemo(() => ({ ...TIMELINE_SPACING }), []);

  const minZoomSpanPct = useMinZoomSpanPct(durationSeconds);
  const attachWheelNavigation = useTimelineWheelNavigation(minZoomSpanPct);
  const wheelTargetRef = useRef<HTMLDivElement | null>(null);

  const eChartOptions: EChartsOption = useMemo(() => {
    return {
      animation: false,
      tooltip: { show: false },
      grid: gridOptions,
      xAxis: xAxisOptions,
      yAxis: yAxisOptions,
      series: seriesOptions,
      dataZoom: [
        {
          type: 'slider',
          show: false,
          realtime: true,
          filterMode: 'none',
          minSpan: minZoomSpanPct,
        },
        {
          type: 'inside',
          zoomLock: true,
          zoomOnMouseWheel: false,
          moveOnMouseWheel: false,
          throttle: 30,
          filterMode: 'none',
        },
        {
          type: 'inside',
          zoomOnMouseWheel: true,
          moveOnMouseMove: false,
          moveOnMouseWheel: false,
          throttle: 30,
          filterMode: 'none',
          minSpan: minZoomSpanPct,
        },
      ],
    } as EChartsOption;
  }, [gridOptions, minZoomSpanPct, xAxisOptions, yAxisOptions, seriesOptions]);

  const isDraggingRef = useRef(false);

  // `onChartReady` runs exactly once per chart instance, so its closures
  // capture the initial values of `showTooltip` / `onHoverChange`. Refs let
  // those closures read the current values on every event without re-binding
  // listeners or making `onChartReady` re-run.
  const showTooltipRef = useRef(showTooltip);
  // oxlint-disable-next-line react-hooks/refs -- latest-value mirror, only read from callbacks/effects
  showTooltipRef.current = showTooltip;
  const onHoverChangeRef = useRef(onHoverChange);
  // oxlint-disable-next-line react-hooks/refs -- latest-value mirror, only read from callbacks/effects
  onHoverChangeRef.current = onHoverChange;
  // Keep the bin boundaries current for the chart's pointer listeners after a zoom refetch.
  const binDurationMs = (Object.values(series)[0]?.binDuration ?? 0) * 1_000;
  const binsRef = useRef({ timestamps, binDurationMs });
  // oxlint-disable-next-line react-hooks/refs -- latest-value mirror, only read from callbacks/effects
  binsRef.current = { timestamps, binDurationMs };

  const onChartReady = (instance: EChartsInstance) => {
    const dom = instance.getDom();
    const outsideTimelineViz = (e: PointerEvent) => {
      const rect = dom.getBoundingClientRect();
      const offsetX = e.clientX - rect.left;
      const offsetY = e.clientY - rect.top;
      return (
        offsetX < TIMELINE_SPACING.left ||
        offsetX > rect.width - TIMELINE_SPACING.right ||
        offsetY < TIMELINE_SPACING.top ||
        offsetY > rect.height - TIMELINE_SPACING.bottom
      );
    };

    // Pointer activity is reported up via `onHoverChange`. The parent owns
    // the tooltip-rendering / shared-state concerns; this component only
    // converts pointer pixels into a bin index so the parent can
    // sample series data without re-doing the search.
    const reportHover = (e: PointerEvent) => {
      if (!showTooltipRef.current) {
        return;
      }
      if (isDraggingRef.current) {
        return;
      }
      if (instance.isDisposed?.()) {
        return;
      }
      const rect = dom.getBoundingClientRect();
      const offsetX = e.clientX - rect.left;
      // Don't report hover if the pointer is outside the timeline
      if (outsideTimelineViz(e)) {
        onHoverChangeRef.current?.(null);
        return;
      }
      let tsMs: number;
      try {
        const v = instance.convertFromPixel({ xAxisIndex: 0 }, offsetX);
        if (v == null || !isFinite(v as number)) {
          return;
        }
        tsMs = v as number;
      } catch {
        return;
      }
      const bins = binsRef.current;
      const idx = findBinIndex(bins.timestamps, bins.binDurationMs, tsMs);
      if (idx < 0) {
        onHoverChangeRef.current?.(null);
        return;
      }
      onHoverChangeRef.current?.({
        dataIndex: idx,
        timestampMs: tsMs,
        clientX: e.clientX,
        clientY: e.clientY,
      });
    };

    const reportLeave = () => onHoverChangeRef.current?.(null);

    dom.addEventListener('pointermove', reportHover);
    dom.addEventListener('pointerleave', reportLeave);
    dom.addEventListener('pointercancel', reportLeave);
    dom.addEventListener('pointerdown', () => {
      isDraggingRef.current = true;
      reportLeave();
    });
    dom.addEventListener('pointerup', () => {
      isDraggingRef.current = false;
    });

    attachWheelNavigation(instance, wheelTargetRef.current ?? undefined);
    onReady?.(instance);
  };

  // If this Timeline is unmounted while the pointer is over it (e.g. a tree
  // row is virtualized away mid-hover, or ResourceTimeline swaps to a
  // skeleton on refetch), no DOM `pointerleave` will fire. Tell the parent
  // explicitly so it can clear any tooltip state it owns.
  useEffect(() => {
    return () => {
      onHoverChangeRef.current?.(null);
    };
  }, []);

  const style = useMemo(() => ({ width: '100%', height: '100%' }), []);
  const opts = useMemo(() => ({ renderer: 'svg' }) as Opts, []);

  const { handleChartReady } = useChartConnect({
    durationSeconds,
    chartGroup: CHART_GROUP,
    onReady: onChartReady,
  });

  return (
    <TimelinePointerArea ref={wheelTargetRef} className="h-full w-full">
      {(yAxisLabel != null || maxValue != null) && (
        <div
          className="absolute z-[8] pointer-events-none flex flex-col items-start gap-px text-[10px] leading-none"
          style={{
            top: TIMELINE_SPACING.top + 1,
            left: TIMELINE_SPACING.left + 1,
            fontFamily: TIMELINE_MONO_FONT,
            color: textColor,
          }}
        >
          <span
            className="w-fit rounded-sm px-1 py-0.5"
            style={{ background: labelBackgroundColor }}
          >
            {maxValue !== null ? formatAxisValue(maxValue) : '-'}
          </span>
          {yAxisLabel != null && (
            <span
              className="w-fit rounded-sm px-1 py-0.5"
              style={{ background: labelBackgroundColor }}
            >
              {yAxisLabel}
            </span>
          )}
        </div>
      )}
      <EChartsReactCore
        echarts={echarts}
        theme={themeName}
        opts={opts}
        option={eChartOptions}
        style={style}
        onChartReady={handleChartReady}
        notMerge={false}
        lazyUpdate={false}
        replaceMerge={['series']}
        autoResize={false}
      />
    </TimelinePointerArea>
  );
}

/** Find the bin containing the pointer in the half-open span of the fetched bins. */
function findBinIndex(timestamps: number[], binDurationMs: number, ts: number): number {
  const lastStart = timestamps[timestamps.length - 1];
  if (lastStart === undefined || ts >= lastStart + binDurationMs) {
    return -1;
  }

  // Find the first left edge after the pointer. The preceding bin contains it.
  let lo = 0;
  let hi = timestamps.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if ((timestamps[mid] ?? Infinity) <= ts) {
      lo = mid + 1;
    } else {
      hi = mid;
    }
  }
  return lo - 1;
}
