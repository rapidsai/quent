// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { act, renderHook } from '@testing-library/react';
import type { EChartsInstance } from 'echarts-for-react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';
import { echarts } from './echarts';
import { useChartResize } from './useChartResize';

let notifyResize: () => void;

class ResizeObserverMock {
  constructor(callback: () => void) {
    notifyResize = callback;
  }

  observe() {}
  disconnect() {}
}

function createChart(containerWidth: number, chartWidth: number) {
  const dom = document.createElement('div');
  Object.defineProperties(dom, {
    clientWidth: { get: () => containerWidth },
    clientHeight: { value: 50 },
  });
  const resize = vi.fn(() => {
    chartWidth = containerWidth;
  });
  const flush = vi.fn();
  const isDisposed = vi.fn(() => false);
  const instance = {
    getDom: () => dom,
    getWidth: () => chartWidth,
    getHeight: () => 50,
    getZr: () => ({ flush }),
    isDisposed,
    resize,
  } as unknown as EChartsInstance;

  return {
    instance,
    resize,
    flush,
    isDisposed,
    setContainerWidth: (width: number) => {
      containerWidth = width;
    },
  };
}

describe('useChartResize', () => {
  beforeEach(() => {
    vi.stubGlobal('ResizeObserver', ResizeObserverMock);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('corrects a stale chart width synchronously on ready', () => {
    const chart = createChart(900, 180);
    const { result } = renderHook(() => useChartResize());

    act(() => result.current.handleChartReady(chart.instance));

    expect(chart.resize).toHaveBeenCalledExactlyOnceWith({ width: 'auto', height: 'auto' });
    expect(chart.instance.getWidth()).toBe(900);
  });

  it('resizes if the container grows before the first observer notification', () => {
    const chart = createChart(180, 180);
    const { result } = renderHook(() => useChartResize());

    act(() => result.current.handleChartReady(chart.instance));
    expect(chart.resize).not.toHaveBeenCalled();

    chart.setContainerWidth(900);
    act(notifyResize);

    expect(chart.resize).toHaveBeenCalledExactlyOnceWith({ width: 'auto', height: 'auto' });
    expect(chart.instance.getWidth()).toBe(900);
  });

  it('repaints the SVG geometry during the resize notification', () => {
    let width = 180;
    const dom = document.createElement('div');
    Object.defineProperties(dom, {
      clientWidth: { get: () => width },
      clientHeight: { value: 50 },
    });
    const chart = echarts.init(dom, undefined, { renderer: 'svg' });
    try {
      chart.setOption({
        animation: false,
        grid: { left: 0, right: 0, top: 0, bottom: 0, show: true, backgroundColor: '#123456' },
        xAxis: { show: false, min: 0, max: 1 },
        yAxis: { show: false, min: 0, max: 1 },
        series: [
          {
            type: 'line',
            data: [
              [0, 0],
              [1, 1],
            ],
          },
        ],
      });
      const gridPath = () => dom.querySelector('path[fill="#123456"]')?.getAttribute('d');
      expect(gridPath()).toContain('l180 0');
      const { result } = renderHook(() => useChartResize());
      act(() => result.current.handleChartReady(chart));

      width = 900;
      act(notifyResize);

      expect(dom.querySelector('svg')).toHaveAttribute('width', '900');
      expect(gridPath()).toContain('l900 0');
    } finally {
      chart.dispose();
    }
  });

  it('preserves the entrance animation at a matching size and handles later resizes', () => {
    const chart = createChart(900, 900);
    const { result } = renderHook(() => useChartResize());

    act(() => result.current.handleChartReady(chart.instance));
    act(notifyResize);
    expect(chart.resize).not.toHaveBeenCalled();
    expect(chart.flush).not.toHaveBeenCalled();

    chart.setContainerWidth(700);
    act(notifyResize);
    expect(chart.resize).toHaveBeenCalledExactlyOnceWith({ width: 'auto', height: 'auto' });

    chart.setContainerWidth(600);
    chart.isDisposed.mockReturnValue(true);
    act(notifyResize);
    expect(chart.resize).toHaveBeenCalledTimes(1);
  });

  it('waits for a measurable width when the container starts hidden', () => {
    const chart = createChart(0, 180);
    const { result } = renderHook(() => useChartResize());

    act(() => result.current.handleChartReady(chart.instance));
    act(notifyResize);
    expect(chart.resize).not.toHaveBeenCalled();

    chart.setContainerWidth(900);
    act(notifyResize);
    expect(chart.instance.getWidth()).toBe(900);
  });
});
