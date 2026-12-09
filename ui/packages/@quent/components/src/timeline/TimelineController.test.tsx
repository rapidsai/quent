// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { ReactNode, Ref } from 'react';
import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vite-plus/test';
import { TimelineController } from './TimelineController';

const mocks = vi.hoisted(() => ({
  zoomRange: { start: 0, end: 10 },
  playheadTimeS: 8 as number | null,
  playheadLineTimeMs: 8000 as number | null,
  setIsPlaying: vi.fn(),
  setPlayheadTimeS: vi.fn(),
  setPlayheadLineTimeMs: vi.fn(),
}));

vi.mock('@quent/hooks', async importOriginal => ({
  ...(await importOriginal<typeof import('@quent/hooks')>()),
  useColorResolver: () => () => '#123456',
  useZoomRange: () => mocks.zoomRange,
  usePlayheadTimeS: () => mocks.playheadTimeS,
  usePlayheadLineTimeMs: () => mocks.playheadLineTimeMs,
  useSetDataFlowIsPlaying: () => mocks.setIsPlaying,
  useSetPlayheadTimeS: () => mocks.setPlayheadTimeS,
  useSetPlayheadLineTimeMs: () => mocks.setPlayheadLineTimeMs,
}));

vi.mock('../lib/echartsReactCore', () => ({
  EChartsReactCore: () => <div data-testid="controller-chart" />,
}));

vi.mock('../lib/useChartConnect', () => ({
  useChartConnect: () => ({ handleChartReady: vi.fn() }),
}));

vi.mock('../lib/useMinZoomSpanPct', () => ({
  useMinZoomSpanPct: () => 1,
}));

vi.mock('./timelineEchartsTheme', () => ({
  useTimelineEchartsTheme: () => ({
    themeName: 'light',
    controllerGridBackgroundColor: 'transparent',
  }),
}));

vi.mock('./TimelinePointerArea', () => ({
  TimelinePointerArea: ({ children, ref }: { children: ReactNode; ref: Ref<HTMLDivElement> }) => (
    <div ref={ref}>{children}</div>
  ),
}));

vi.mock('./PlayheadLine', () => ({
  PlayheadLine: () => null,
}));

describe('TimelineController', () => {
  afterEach(() => {
    mocks.zoomRange = { start: 0, end: 10 };
    mocks.playheadTimeS = 8;
    mocks.playheadLineTimeMs = 8000;
    mocks.setIsPlaying.mockReset();
    mocks.setPlayheadTimeS.mockReset();
    mocks.setPlayheadLineTimeMs.mockReset();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it('waits for a measurable pane after a query switch without remounting on resize', () => {
    const clientWidth = vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(900);
    let notifyResize: (width: number) => void = () => {};
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(callback: ResizeObserverCallback) {
          notifyResize = width =>
            callback([{ contentRect: { width } } as ResizeObserverEntry], this);
        }
        observe() {}
        unobserve() {}
        disconnect() {}
      }
    );
    const { rerender } = render(
      <TimelineController key="query-a" durationSeconds={10} isDark={false} />
    );
    const firstChart = screen.getByTestId('controller-chart');

    clientWidth.mockReturnValue(0);
    rerender(<TimelineController key="query-b" durationSeconds={20} isDark={false} />);
    expect(screen.queryByTestId('controller-chart')).not.toBeInTheDocument();

    act(() => notifyResize(900));
    const secondChart = screen.getByTestId('controller-chart');
    expect(secondChart).not.toBe(firstChart);

    act(() => notifyResize(0));
    act(() => notifyResize(700));
    expect(screen.getByTestId('controller-chart')).toBe(secondChart);
  });

  it('clamps and pauses the playhead when panning moves the viewport past it', () => {
    const { rerender } = render(
      <TimelineController durationSeconds={10} isDark={false} onZoomChange={vi.fn()} />
    );
    expect(mocks.setPlayheadTimeS).not.toHaveBeenCalled();
    expect(mocks.setPlayheadLineTimeMs).not.toHaveBeenCalled();

    mocks.zoomRange = { start: 2, end: 5 };
    rerender(<TimelineController durationSeconds={10} isDark={false} onZoomChange={vi.fn()} />);

    expect(mocks.setPlayheadTimeS).toHaveBeenCalledWith(5);
    expect(mocks.setPlayheadLineTimeMs).toHaveBeenCalledWith(5000);
    expect(mocks.setIsPlaying).toHaveBeenCalledWith(false);
  });
});
