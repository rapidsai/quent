// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { fireEvent, render } from '@testing-library/react';
import type { EChartsInstance } from 'echarts-for-react';
import { describe, expect, it, vi } from 'vite-plus/test';
import type { EChartsOption } from '../lib/echarts';
import { Timeline } from './Timeline';

const { chart } = vi.hoisted(() => ({
  chart: vi.fn<
    (props: { option: EChartsOption; onChartReady: (instance: EChartsInstance) => void }) => null
  >(() => null),
}));

vi.mock('../lib/echartsReactCore', () => ({ EChartsReactCore: chart }));
vi.mock('../lib/useChartConnect', () => ({
  useChartConnect: ({ onReady }: { onReady: (instance: EChartsInstance) => void }) => ({
    handleChartReady: onReady,
  }),
}));
vi.mock('../lib/useTimelineWheelNavigation', () => ({
  useTimelineWheelNavigation: () => () => {},
}));
vi.mock('./useVisibleMaxValue', () => ({ useVisibleMaxValue: () => null }));
vi.mock('./TimelinePointerArea', () => ({
  TimelinePointerArea: ({ children }: { children: React.ReactNode }) => children,
}));

function renderTimeline(values = [0, 1, 2], timestamps = [1000, 2000, 3000]) {
  const onHoverChange = vi.fn();
  render(
    <Timeline
      durationSeconds={6}
      series={{ usage: { binDuration: 1, color: '#123456', formatter: String, values } }}
      timestamps={timestamps}
      marks={[{ label: 'Task', stateName: 'running', xStart: 1500, xEnd: 2500, color: '#654321' }]}
      isDark={false}
      onHoverChange={onHoverChange}
    />
  );

  const props = chart.mock.lastCall![0];
  const dom = document.createElement('div');
  dom.getBoundingClientRect = () => new DOMRect(0, 0, 6010, 100);
  props.onChartReady({
    getDom: () => dom,
    convertFromPixel: (_finder: unknown, x: number) => x,
  } as unknown as EChartsInstance);

  return {
    series: props.option.series,
    hoverAt: (timestamp: number) => {
      onHoverChange.mockClear();
      fireEvent.pointerMove(dom, { clientX: timestamp, clientY: 50 });
      return onHoverChange.mock.lastCall?.[0];
    },
  };
}

describe('Timeline resource bins', () => {
  it('draws steps from each left edge through the final bin without moving entity marks', () => {
    const { series } = renderTimeline();
    expect(series).toEqual([
      expect.objectContaining({
        step: 'end',
        data: [
          [1000, 0],
          [2000, 1],
          [3000, 2],
          [4000, 2],
        ],
      }),
      expect.objectContaining({
        data: [[1500, 0], expect.objectContaining({ value: [1500, 1] }), [2500, 1], [2500, 0]],
      }),
    ]);
  });

  it('reports the bin containing the pointer throughout the fetched span', () => {
    const { hoverAt } = renderTimeline();
    expect(hoverAt(1750)).toMatchObject({ dataIndex: 0, timestampMs: 1750 });
    expect(hoverAt(2000)).toMatchObject({ dataIndex: 1 });
    expect(hoverAt(2999)).toMatchObject({ dataIndex: 1 });
    expect(hoverAt(3000)).toMatchObject({ dataIndex: 2 });
    expect(hoverAt(3999)).toMatchObject({ dataIndex: 2 });
    expect(hoverAt(4000)).toBeNull();
    expect(hoverAt(999)).toBeNull();
  });

  it('draws a single bin through its right edge and leaves empty series empty', () => {
    expect(renderTimeline([2], [1000]).series).toEqual([
      expect.objectContaining({
        data: [
          [1000, 2],
          [2000, 2],
        ],
      }),
      expect.anything(),
    ]);
    expect(renderTimeline([], []).series).toEqual([
      expect.objectContaining({ data: [] }),
      expect.anything(),
    ]);
  });
});
