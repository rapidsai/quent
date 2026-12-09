// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useCallback, useEffect, useRef } from 'react';
import type { EChartsInstance } from 'echarts-for-react';

/**
 * Wires up the same real-time ResizeObserver used by `useChartConnect` for
 * charts that don't need to join the timeline connect group.
 *
 * Pass `autoResize={false}` to `ReactEChartsComponent` and forward
 * `handleChartReady` to its `onChartReady` prop.
 */
export function useChartResize() {
  const instanceRef = useRef<EChartsInstance | null>(null);
  const resizeCleanupRef = useRef<(() => void) | null>(null);

  const handleChartReady = useCallback((instance: EChartsInstance) => {
    instanceRef.current = instance;
    resizeCleanupRef.current?.();
    resizeCleanupRef.current = null;
    const dom = instance.getDom();
    const resizeIfNeeded = () => {
      if (instance.isDisposed()) {
        return;
      }

      const { clientWidth, clientHeight } = dom;
      if (
        clientWidth > 0 &&
        clientHeight > 0 &&
        (instance.getWidth() !== clientWidth || instance.getHeight() !== clientHeight)
      ) {
        instance.resize({ width: 'auto', height: 'auto' });
        // Resize changes the SVG viewport immediately but leaves its paths stale until the next frame.
        instance.getZr().flush();
      }
    };

    // Correct stale dimensions before paint without interrupting animations at the right size.
    resizeIfNeeded();
    if (typeof ResizeObserver !== 'undefined') {
      const observer = new ResizeObserver(resizeIfNeeded);
      observer.observe(dom);
      resizeCleanupRef.current = () => observer.disconnect();
    }
  }, []);

  useEffect(
    () => () => {
      resizeCleanupRef.current?.();
      resizeCleanupRef.current = null;
    },
    []
  );

  return { handleChartReady, instanceRef };
}
