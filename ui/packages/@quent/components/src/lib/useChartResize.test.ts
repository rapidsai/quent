// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { act, renderHook } from '@testing-library/react';
import type { EChartsInstance } from 'echarts-for-react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';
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
  const isDisposed = vi.fn(() => false);
  const instance = {
    getDom: () => dom,
    getWidth: () => chartWidth,
    getHeight: () => 50,
    isDisposed,
    resize,
  } as unknown as EChartsInstance;

  return {
    instance,
    resize,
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

  it('preserves the entrance animation at a matching size and handles later resizes', () => {
    const chart = createChart(900, 900);
    const { result } = renderHook(() => useChartResize());

    act(() => result.current.handleChartReady(chart.instance));
    act(notifyResize);
    expect(chart.resize).not.toHaveBeenCalled();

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
