// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { describe, expect, it, vi } from 'vite-plus/test';
import type { TreeTableItem } from '@quent/components';
import { EntityTypeKey } from '@quent/utils';
import { fireEvent, render, screen } from '@testing-library/react';
import {
  createSyntheticSubRow,
  createTimelineSubRow,
  mapTreeItems,
  TimelineSubRowLabel,
} from './subRow';

function item(id: string, type: string, children?: TreeTableItem[]): TreeTableItem {
  return { id, type, entity: {} as TreeTableItem['entity'], children };
}

describe('mapTreeItems', () => {
  it('appends a sibling after matching children', () => {
    const root = item('root', 'group', [item('res-1', EntityTypeKey.Resource)]);
    const next = mapTreeItems(root, (_self, children) => {
      const rewritten: TreeTableItem[] = [];
      for (const child of children) {
        rewritten.push(child);
        if (child.type === EntityTypeKey.Resource) {
          rewritten.push(createSyntheticSubRow(`${child.id}-sub`, 'sub'));
        }
      }
      return rewritten;
    });
    expect(next.children?.map(child => child.id)).toEqual(['res-1', 'res-1-sub']);
  });

  it('prepends a child on matching nodes, including leaves', () => {
    const root = item('root', 'group', [item('worker-1', EntityTypeKey.Resource)]);
    const next = mapTreeItems(root, (self, children) =>
      self.id === 'worker-1'
        ? [createSyntheticSubRow(`${self.id}-ops`, 'ops'), ...children]
        : children
    );
    expect(next.children?.[0]?.children?.map(child => child.id)).toEqual(['worker-1-ops']);
  });
});

describe('createTimelineSubRow', () => {
  it('keeps its label as plain text', () => {
    const subRow = createTimelineSubRow({
      id: 'demo',
      rowType: 'demo-row',
      label: 'Demo',
      injectRows: root => root,
      renderTimeline: () => null,
    });

    expect(subRow.label).toBe('Demo');
  });

  it('labels the attached chart row', () => {
    const subRow = createTimelineSubRow({
      id: 'demo',
      rowType: 'demo-row',
      label: 'Demo',
      injectRows: root => root,
      renderTimeline: () => null,
    });
    const chartRow = item('__demo_row__owner', 'demo-row') as never;

    expect(subRow.renderLabel(chartRow)).not.toBeNull();
  });
});

describe('createTimelineSubRow timelines', () => {
  const subRow = createTimelineSubRow({
    id: 'demo',
    rowType: 'demo-row',
    label: 'Demo',
    injectRows: root => root,
    renderTimeline: chartRow => `chart for ${chartRow.id}`,
  });
  const attachedRow = createSyntheticSubRow('__demo_row__owner', 'demo-row') as never;

  it('shows the chart in the attached row', () => {
    render(<>{subRow.renderTimeline(attachedRow)}</>);

    expect(screen.getByText('chart for __demo_row__owner')).toBeInTheDocument();
  });

  it('keeps a click on the chart from selecting the attached row', () => {
    const toggle = vi.fn();
    const chartSubRow = createTimelineSubRow({
      id: 'demo',
      rowType: 'demo-row',
      label: 'Demo',
      injectRows: root => root,
      renderTimeline: () => <button type="button">bar</button>,
    });
    render(<div onClick={toggle}>{chartSubRow.renderTimeline(attachedRow)}</div>);

    fireEvent.click(screen.getByText('bar'));

    expect(toggle).not.toHaveBeenCalled();
  });
});

describe('TimelineSubRowLabel', () => {
  it('shows only the label by default', () => {
    render(<TimelineSubRowLabel>Entities</TimelineSubRowLabel>);

    expect(screen.getByText('Entities')).toBeInTheDocument();
    expect(screen.queryByText('Worker: worker-0')).not.toBeInTheDocument();
  });

  it('shows the description in the same column as the label', () => {
    render(<TimelineSubRowLabel description="Worker: worker-0">Entities</TimelineSubRowLabel>);

    expect(screen.getByText('Worker: worker-0').parentElement).toBe(
      screen.getByText('Entities').parentElement
    );
  });
});
