// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { EChartsReactCore } from '../lib/echartsReactCore';
import { echarts } from '../lib/echarts';
import type { EChartsOption } from '../lib/echarts';
import type { EChartsInstance } from 'echarts-for-react';
import {
  COLOR_REGISTRY_KEYS,
  useColorResolver,
  usePlayheadLineTimeMs,
  usePlayheadTimeS,
  useSetDataFlowIsPlaying,
  useSetPlayheadLineTimeMs,
  useSetPlayheadTimeS,
  useZoomRange,
} from '@quent/hooks';
import { clamp, formatDuration } from '@quent/utils';
import type { ZoomRange } from '@quent/utils';
import {
  ALL_FSMS_COLORS,
  buildBinnedTimelineSeries,
  getAdaptiveNumBins,
  getTimelineXAxisIntervalMs,
} from '../lib/timeline.utils';
import { useChartConnect } from '../lib/useChartConnect';
import { useMinZoomSpanPct } from '../lib/useMinZoomSpanPct';
import { TIMELINE_X_AXIS_ANIMATION, TIMELINE_SPACING } from './types';
import type { SingleTimelineResponse } from '@quent/utils';
import { useTimelineEchartsTheme } from './timelineEchartsTheme';
import { Opts } from 'echarts-for-react/lib/types';
import { PlayheadLine } from './PlayheadLine';
import { TimelinePointerArea } from './TimelinePointerArea';

const CONTROLLER_HEIGHT = 50;
const CONTROLLER_TOP_HEADROOM_RATIO = 0.2;
// Width budget per axis label. Sized aggressively (well past the raw glyph width)
// so labels thin out early as the controller narrows.
const CONTROLLER_PX_PER_LABEL = 110;
const CONTROLLER_MIN_LABELS = 2;
const CONTROLLER_MAX_LABELS = 10;
/** Reserves space for the top-positioned xAxis labels. */
const CONTROLLER_GRID_TOP = 20;
// Balanced with CONTROLLER_GRID_TOP so the chart area is centered in the controller height.
const CONTROLLER_GRID_BOTTOM = 10;
// Shifts the datazoom slider up so it overlaps the label row instead of sitting flush with the chart.
const DATAZOOM_TOP_OFFSET = 5;
// ECharts insets the slider track to make room for its handles.
const DATAZOOM_HANDLE_INSET = 3;

type TimelineControllerProps = {
  durationSeconds: number;
  height?: number;
  timelineData?: SingleTimelineResponse | null;
  onZoomChange?: (range: ZoomRange) => void;
  isDark: boolean;
};

/** Zoom controller bar with datazoom slider and optional background timeline data. */
export function TimelineController({
  durationSeconds,
  height = CONTROLLER_HEIGHT,
  timelineData,
  onZoomChange,
  isDark,
}: TimelineControllerProps) {
  const { themeName, controllerGridBackgroundColor } = useTimelineEchartsTheme(isDark);
  const allFsmsColor = ALL_FSMS_COLORS[isDark ? 'dark' : 'light'];
  const colorFsmState = useColorResolver(COLOR_REGISTRY_KEYS.FSM_STATES);

  const { timestamps, seriesData } = useMemo(() => {
    if (timelineData) {
      const { timestamps: ts, series } = buildBinnedTimelineSeries(
        timelineData.data,
        timelineData.config,
        colorFsmState,
        allFsmsColor
      );
      const entries = Object.entries(series);
      const values = entries.length > 0 ? entries[0][1].values : null;
      return { timestamps: ts, seriesData: values };
    } else {
      const numBins = getAdaptiveNumBins();
      const binDurationMs = (durationSeconds * 1000) / numBins;
      const ts = Array.from({ length: numBins }, (_, i) => i * binDurationMs);
      return { timestamps: ts, seriesData: null };
    }
  }, [timelineData, durationSeconds, colorFsmState, allFsmsColor]);

  const hasSeriesData = useMemo(() => Boolean(seriesData && seriesData.length > 0), [seriesData]);

  const seriesOptions = useMemo(() => {
    const toTimePoints = (values: number[]) =>
      values.map((value, index) => [timestamps[index], value] as [number, number]);

    const zoomControlSeries = {
      name: 'zoom-control',
      type: 'line',
      xAxisIndex: 1,
      data: toTimePoints(Array(timestamps.length).fill(0)),
      symbol: 'none',
      lineStyle: { width: 0 },
      areaStyle: { opacity: 0 },
      silent: true,
      emphasis: { disabled: true },
      z: 1,
    };
    const staticValues: number[] | null = hasSeriesData
      ? seriesData
      : Array(timestamps.length).fill(0);
    // Color comes from the timeline theme's `rollupTimelineColor` palette entry.
    const staticDisplaySeries = {
      name: 'static-display',
      type: 'line',
      xAxisIndex: 0,
      data: toTimePoints(staticValues ?? []),
      symbol: 'none',
      lineStyle: { width: 1 },
      areaStyle: { opacity: 0.8 },
      silent: true,
      emphasis: { disabled: true },
      step: 'middle',
      ...TIMELINE_X_AXIS_ANIMATION,
      z: 1,
    };

    // staticDisplaySeries first so ECharts treats xAxis[0] (full range) as
    // the primary tooltip axis — synced times outside xAxis[1]'s zoom render.
    return [staticDisplaySeries, zoomControlSeries];
  }, [timestamps, hasSeriesData, seriesData]);

  const endTimeMillis = durationSeconds * 1000;

  const containerRef = useRef<HTMLDivElement | null>(null);
  const [containerWidth, setContainerWidth] = useState(0);
  useLayoutEffect(() => {
    const el = containerRef.current;
    if (!el) {
      return;
    }

    const measure = (width: number) => {
      // Wait for layout on mount, but keep the chart alive if the pane is later collapsed.
      if (width > 0) {
        setContainerWidth(width);
      }
    };
    measure(el.clientWidth);

    if (typeof ResizeObserver === 'undefined') {
      return;
    }
    const observer = new ResizeObserver(entries => {
      const entry = entries[0];
      if (entry) {
        measure(entry.contentRect.width);
      }
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const staticXAxisOptions = useMemo(() => {
    // Subtract grid right padding so labels are budgeted against the actual plot area.
    const plotWidth = Math.max(0, containerWidth - TIMELINE_SPACING.right);
    const labelBudget = Math.floor(plotWidth / CONTROLLER_PX_PER_LABEL);
    const targetSplits = Math.min(
      CONTROLLER_MAX_LABELS,
      Math.max(CONTROLLER_MIN_LABELS, labelBudget)
    );
    const interval = getTimelineXAxisIntervalMs(endTimeMillis, targetSplits);

    return {
      boundaryGap: [0, 0] as [number, number],
      type: 'value',
      show: true,
      position: 'top',
      min: 0,
      max: endTimeMillis,
      interval,
      // Re-enable ticks the shared theme disables; default `inside: false`
      // points them up toward the top-positioned labels.
      axisTick: { show: true, alignWithLabel: true },
      axisLabel: {
        hideOverlap: false,
        // Keeps min/max axis labels contained within the chart
        alignMinLabel: 'left',
        alignMaxLabel: 'right',
        formatter: (value: number) => {
          return formatDuration(Number(value));
        },
      },
      splitLine: { show: true, lineStyle: { type: 'solid' } },
      axisPointer: { show: false },
    };
  }, [endTimeMillis, containerWidth]);

  const zoomXAxisOptions = useMemo(
    () => ({
      boundaryGap: [0, 0] as [number, number],
      type: 'value',
      show: false,
      min: 0,
      max: endTimeMillis,
      axisLine: { show: false },
      axisTick: { show: false },
      axisLabel: { show: false },
      splitLine: { show: false },
      // Suppress pointer on the dataZoom'd axis — only xAxis[0] draws the crosshair.
      axisPointer: { show: false },
    }),
    [endTimeMillis]
  );

  const yAxisOptions = useMemo(() => {
    if (hasSeriesData) {
      return {
        type: 'value',
        show: false,
        min: 'dataMin',
        max: (value: { min: number; max: number }) => {
          const range = Math.max(value.max - value.min, 1);
          return value.max + range * CONTROLLER_TOP_HEADROOM_RATIO;
        },
        splitLine: { show: false },
      };
    }
    return {
      type: 'value',
      show: false,
      min: 0,
      max: 'datamax',
      splitLine: { show: false },
    };
  }, [hasSeriesData]);

  const gridOptions = useMemo(
    () => ({
      ...TIMELINE_SPACING,
      top: CONTROLLER_GRID_TOP,
      bottom: CONTROLLER_GRID_BOTTOM,
      backgroundColor: controllerGridBackgroundColor,
    }),
    [controllerGridBackgroundColor]
  );

  const minZoomSpanPct = useMinZoomSpanPct(durationSeconds);

  const eChartOptions: EChartsOption = useMemo(() => {
    return {
      tooltip: { show: false },
      grid: gridOptions,
      dataZoom: [
        {
          type: 'slider',
          show: true,
          z: 10,
          xAxisIndex: [1],
          realtime: true,
          filterMode: 'none',
          minSpan: minZoomSpanPct,
          left: TIMELINE_SPACING.left - DATAZOOM_HANDLE_INSET,
          top: CONTROLLER_GRID_TOP - DATAZOOM_TOP_OFFSET,
          height: height - CONTROLLER_GRID_TOP - CONTROLLER_GRID_BOTTOM,
          brushSelect: true,
          // Built-in labels disabled — replaced by custom DOM chips below.
          showDetail: false,
        },
        {
          type: 'inside',
          xAxisIndex: [1],
          realtime: true,
          filterMode: 'none',
          zoomLock: true,
          zoomOnMouseWheel: false,
          moveOnMouseMove: false,
        },
        {
          type: 'inside',
          xAxisIndex: [1],
          realtime: true,
          filterMode: 'none',
          zoomOnMouseWheel: true,
          moveOnMouseMove: false,
          moveOnMouseWheel: false,
          minSpan: minZoomSpanPct,
        },
      ],
      xAxis: [staticXAxisOptions, zoomXAxisOptions],
      yAxis: yAxisOptions,
      series: seriesOptions,
    } as EChartsOption;
  }, [
    gridOptions,
    height,
    minZoomSpanPct,
    staticXAxisOptions,
    zoomXAxisOptions,
    yAxisOptions,
    seriesOptions,
  ]);

  const handleDataZoom = useMemo(() => {
    if (!onZoomChange) {
      return undefined;
    }
    return {
      dataZoom: (params: {
        start?: number;
        end?: number;
        batch?: Array<{ start?: number; end?: number }>;
      }) => {
        let start: number | undefined;
        let end: number | undefined;
        if (params.start !== undefined && params.end !== undefined) {
          start = params.start;
          end = params.end;
        } else if (params.batch?.[0]) {
          start = params.batch[0].start;
          end = params.batch[0].end;
        }
        if (start !== undefined && end !== undefined) {
          selfTriggeredRef.current = true;
          onZoomChange({
            start: (start / 100) * durationSeconds,
            end: (end / 100) * durationSeconds,
          });
        }
      },
    };
  }, [onZoomChange, durationSeconds]);

  const selfTriggeredRef = useRef(false);
  const [chartInstance, setChartInstance] = useState<EChartsInstance | null>(null);

  const zoomRange = useZoomRange();
  const playheadTimeS = usePlayheadTimeS();
  const playheadLineTimeMs = usePlayheadLineTimeMs();
  const setPlayheadTimeS = useSetPlayheadTimeS();
  const setPlayheadLineTimeMs = useSetPlayheadLineTimeMs();
  const setIsPlaying = useSetDataFlowIsPlaying();
  useEffect(() => {
    const viewportStartS = Math.min(zoomRange.start, zoomRange.end);
    const viewportEndS = Math.max(zoomRange.start, zoomRange.end);
    let wasClamped = false;

    if (playheadTimeS != null) {
      const nextPlayheadTimeS = clamp(playheadTimeS, viewportStartS, viewportEndS);
      if (nextPlayheadTimeS !== playheadTimeS) {
        setPlayheadTimeS(nextPlayheadTimeS);
        wasClamped = true;
      }
    }

    if (playheadLineTimeMs != null) {
      const nextPlayheadLineTimeMs = clamp(
        playheadLineTimeMs,
        viewportStartS * 1000,
        viewportEndS * 1000
      );
      if (nextPlayheadLineTimeMs !== playheadLineTimeMs) {
        setPlayheadLineTimeMs(nextPlayheadLineTimeMs);
        wasClamped = true;
      }
    }

    if (wasClamped) {
      setIsPlaying(false);
    }
  }, [
    playheadLineTimeMs,
    playheadTimeS,
    setIsPlaying,
    setPlayheadLineTimeMs,
    setPlayheadTimeS,
    zoomRange.end,
    zoomRange.start,
  ]);
  const pointerRange = useMemo(
    () =>
      durationSeconds > 0
        ? {
            start: Math.min(1, Math.max(0, zoomRange.start / durationSeconds)),
            end: Math.min(1, Math.max(0, zoomRange.end / durationSeconds)),
          }
        : { start: 0, end: 1 },
    [durationSeconds, zoomRange.end, zoomRange.start]
  );

  const onChartReady = useCallback((instance: EChartsInstance) => {
    setChartInstance(instance);
  }, []);

  const { handleChartReady } = useChartConnect({
    durationSeconds,
    activateBrushSelect: true,
    onReady: onChartReady,
  });

  // Restore the persisted zoom on range change or instance (re)creation.
  useEffect(() => {
    if (selfTriggeredRef.current) {
      selfTriggeredRef.current = false;
      return;
    }
    if (!chartInstance || durationSeconds === 0) {
      return;
    }

    const startPct = (zoomRange.start / durationSeconds) * 100;
    const endPct = (zoomRange.end / durationSeconds) * 100;

    // Mute our own dispatch so the echoed dataZoom event doesn't overwrite the atom.
    selfTriggeredRef.current = true;
    chartInstance.dispatchAction({
      type: 'dataZoom',
      dataZoomIndex: 0,
      start: startPct,
      end: endPct,
    });
  }, [chartInstance, zoomRange, durationSeconds]);

  const opts = useMemo(() => ({ renderer: 'svg' }) as Opts, []);
  const containerDims = useMemo(() => ({ width: '100%', height: `${height}px` }), [height]);

  return (
    <TimelinePointerArea
      ref={containerRef}
      style={containerDims}
      range={pointerRange}
      data-testid="timeline-controller"
      data-zoom-start={zoomRange.start}
      data-zoom-end={zoomRange.end}
    >
      {containerWidth > 0 && (
        <EChartsReactCore
          echarts={echarts}
          theme={themeName}
          option={eChartOptions}
          style={containerDims}
          onChartReady={handleChartReady}
          onEvents={handleDataZoom}
          notMerge={false}
          lazyUpdate
          opts={opts}
          autoResize={false}
        />
      )}
      <PlayheadLine instance={chartInstance} draggable showIndicator />
    </TimelinePointerArea>
  );
}
