// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useEffect, useMemo, useRef, useState } from 'react';
import type { Client } from '@perspective-dev/client';
import type { HTMLPerspectiveViewerElement } from '@perspective-dev/viewer';
import '@perspective-dev/viewer/dist/css/themes.css';
import serverWasmUrl from '@perspective-dev/server/dist/wasm/perspective-server.wasm?url';
import viewerWasmUrl from '@perspective-dev/viewer/dist/wasm/perspective-viewer.wasm?url';
import { useOperatorTable } from '@quent/client';
import { useSelectedPlanId } from '@quent/hooks';
import type { EntityRef, QueryBundle } from '@quent/utils';
import { THEME_DARK, useTheme } from '@/contexts/ThemeContext';

const DEFAULT_GROUP_BY = ['Worker', 'Plan', 'Physical Operator Type', 'Physical Operator Instance'];
const TOOLBAR_STYLE_ID = 'quent-perspective-toolbar';
const PANEL_TITLE_STYLE_ID = 'quent-perspective-panel-title';
const TOOLBAR_STYLE = `
  #status_bar > .section:not(#menu-bar),
  #status_bar > #global_filter_bar,
  #menu-bar > #plugin-settings,
  #menu-bar > .hover-target:not(:has(#reset)) {
    display: none !important;
  }
`;

let perspectiveReady: Promise<typeof import('@perspective-dev/client').default> | undefined;

function initializePerspective() {
  perspectiveReady ??= Promise.all([
    import('@perspective-dev/client'),
    import('@perspective-dev/viewer'),
    import('@perspective-dev/viewer-datagrid'),
  ]).then(async ([perspectiveModule, viewerModule]) => {
    await viewerModule.default.init({
      server: () => fetch(serverWasmUrl),
      viewer: () => fetch(viewerWasmUrl),
    });
    return perspectiveModule.default;
  });
  return perspectiveReady;
}

function showOnlyResetControl(viewer: HTMLPerspectiveViewerElement) {
  const root = viewer.shadowRoot;
  if (!root || root.getElementById(TOOLBAR_STYLE_ID)) {
    return;
  }

  const style = document.createElement('style');
  style.id = TOOLBAR_STYLE_ID;
  style.textContent = TOOLBAR_STYLE;
  root.append(style);
}

function hidePanelTitle(viewer: HTMLPerspectiveViewerElement) {
  for (const tab of viewer.querySelectorAll<HTMLElement>('perspective-viewer-tab')) {
    const root = tab.shadowRoot;
    if (!root || root.getElementById(PANEL_TITLE_STYLE_ID)) {
      continue;
    }

    const style = document.createElement('style');
    style.id = PANEL_TITLE_STYLE_ID;
    style.textContent = '.psp-tab-title { display: none !important; }';
    root.append(style);
  }
}

interface PerspectiveOperatorTableProps {
  engineId: string;
  queryId: string;
  queryBundle: QueryBundle<EntityRef>;
}

export function PerspectiveOperatorTable({
  engineId,
  queryId,
  queryBundle,
}: PerspectiveOperatorTableProps) {
  const viewerRef = useRef<HTMLPerspectiveViewerElement>(null);
  const { theme } = useTheme();
  const selectedPlanId = useSelectedPlanId();
  const { data, isLoading, error } = useOperatorTable({ engineId, queryId });
  const [renderError, setRenderError] = useState<Error | null>(null);
  const includedPlanIds = useMemo(() => {
    if (!selectedPlanId || !queryBundle.entities.plans[selectedPlanId]) {
      return [];
    }

    const childrenByParent = new Map<string | null, string[]>();
    for (const plan of Object.values(queryBundle.entities.plans)) {
      const children = childrenByParent.get(plan.parent) ?? [];
      children.push(plan.id);
      childrenByParent.set(plan.parent, children);
    }

    const included = new Set<string>();
    const pending = [selectedPlanId];
    while (pending.length > 0) {
      const id = pending.pop()!;
      if (included.has(id)) {
        continue;
      }
      included.add(id);
      pending.push(...(childrenByParent.get(id) ?? []));
    }
    return [...included].sort();
  }, [queryBundle.entities.plans, selectedPlanId]);

  useEffect(() => {
    const viewer = viewerRef.current;
    if (!viewer) {
      return;
    }
    const perspectiveTheme = theme === THEME_DARK ? 'Pro Dark' : 'Pro Light';
    viewer.setAttribute('theme', perspectiveTheme);
    void viewer.restore({ theme: perspectiveTheme }).catch(() => {});
  }, [theme]);

  useEffect(() => {
    const viewer = viewerRef.current;
    if (!viewer || !data) {
      return;
    }

    let cancelled = false;
    let client: Client | undefined;

    const load = async () => {
      setRenderError(null);
      const perspective = await initializePerspective();
      if (cancelled) {
        return;
      }

      showOnlyResetControl(viewer);
      client = await perspective.worker();
      const tableName = `operators-${engineId}-${queryId}`;
      const bytes = data.slice().buffer as ArrayBuffer;
      const table = await client.table(bytes, { name: tableName });
      const schema = await table.schema();
      const measures = Object.entries(schema)
        .filter(([, type]) => type === 'float' || type === 'integer')
        .map(([name]) => name);

      if (cancelled) {
        client.terminate();
        return;
      }

      await viewer.load(client);
      await viewer.restore({
        table: tableName,
        plugin: 'Datagrid',
        group_by: DEFAULT_GROUP_BY,
        split_by: [],
        columns: measures,
        filter: [['Plan ID', 'in', includedPlanIds]],
        settings: true,
        theme: viewer.getAttribute('theme') ?? 'Pro Light',
      });
      hidePanelTitle(viewer);
    };

    void load().catch(cause => {
      if (!cancelled) {
        setRenderError(cause instanceof Error ? cause : new Error(String(cause)));
      }
    });

    return () => {
      cancelled = true;
      void viewer.delete().finally(() => client?.terminate());
    };
  }, [data, engineId, includedPlanIds, queryId]);

  if (!selectedPlanId) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-muted-foreground">
        Select a plan on the left to view operators
      </div>
    );
  }

  if (isLoading) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-muted-foreground">
        Loading operator data…
      </div>
    );
  }

  const displayedError = error ?? renderError;
  if (displayedError) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-destructive">
        Unable to load operator pivot: {displayedError.message}
      </div>
    );
  }

  return (
    <perspective-viewer
      ref={viewerRef}
      className="block h-full min-h-0 w-full bg-background"
      aria-label="Operator pivot table"
    />
  );
}
