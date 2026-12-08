// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import React, { useEffect, useLayoutEffect, useMemo, useRef, useState, useCallback } from 'react';
import { useVirtualizer } from '@tanstack/react-virtual';
import * as AccordionPrimitive from '@radix-ui/react-accordion';
import { ChevronRight } from 'lucide-react';
import { cva } from 'class-variance-authority';
import { cn } from '@quent/utils';
import { Button } from './button';
import { ThinScroll } from './thin-scroll';
import { PinnedRowList, type PinnedRowDragArea } from './pinned-row-list';

// Finds the element that scrolls a table, for callers that sync or measure it from outside.
export const TREE_TABLE_SCROLLER_SELECTOR = '[data-tree-table-scroller]';

// Tree-table specific styling variants
const treeVariants = cva(
  'group hover:before:opacity-100 before:absolute before:left-0 before:w-full before:opacity-0 before:h-[2rem] before:-z-10'
);

const selectedTreeVariants = cva('before:opacity-100 text-accent-foreground');

export type IconComponent = React.ComponentType<{ className?: string }>;
interface TreeTableDataItem {
  id: string;
  name?: string;
  icon?: IconComponent;
  selectedIcon?: IconComponent;
  openIcon?: IconComponent;
  children?: TreeTableDataItem[];
  actions?: React.ReactNode;
  onClick?: () => void;
  disabled?: boolean;
  /** Attached rows bypass their parent's disclosure; hidden rows stay in the model but not layout. */
  rowPlacement?: 'attached' | 'hidden';
}

type TreeTableRenderItemParams = {
  item: TreeTableDataItem;
  level: number;
  isLeaf: boolean;
  isSelected: boolean;
  isOpen?: boolean;
  hasChildren: boolean;
};

type FlatTreeRow = {
  item: TreeTableDataItem;
  level: number;
  hasChildren: boolean;
  isOpen: boolean;
};

const rowSurfaceClasses =
  'relative cursor-pointer transition-colors hover:bg-secondary/10 data-[selected=true]:bg-secondary/70';

// Thin left-edge accent bar used to indicate a row's relation to a hovered
// query plan operator
const RowIndicatorBar = () => (
  <div aria-hidden="true" className="absolute left-0 inset-y-0 w-0.5 bg-primary" />
);

type TreeTableRowProps = {
  item: TreeTableDataItem;
  hasChildren: boolean;
  isOpen: boolean;
  isSelected?: boolean;
  isHighlighted?: boolean;
  isIndicated?: boolean;
  isPinned?: boolean;
  minHeight: number;
  chevronLeft: number;
  onClick?: () => void;
  virtual?: {
    index: number;
    start: number;
    measureElement: (element: Element | null) => void;
  };
  children: React.ReactNode;
};

function TreeTableRow({
  item,
  hasChildren,
  isOpen,
  isSelected = false,
  isHighlighted = false,
  isIndicated = false,
  isPinned = false,
  minHeight,
  chevronLeft,
  onClick,
  virtual,
  children,
}: TreeTableRowProps) {
  return (
    <div
      ref={virtual?.measureElement as React.Ref<HTMLDivElement> | undefined}
      data-index={virtual?.index}
      className={cn(
        isPinned
          ? 'relative flex min-w-0 items-center'
          : `flex text-left items-center text-foreground w-full min-w-0 px-0 outline-none ${rowSurfaceClasses}`,
        !isPinned && treeVariants(),
        !isPinned && isSelected && selectedTreeVariants(),
        !isPinned && isHighlighted && 'bg-primary/10 hover:bg-primary/10',
        !isPinned && item.disabled && 'opacity-50 cursor-not-allowed pointer-events-none',
        isPinned && hasChildren && 'cursor-pointer hover:bg-secondary/10'
      )}
      style={
        virtual
          ? {
              position: 'absolute',
              top: 0,
              left: 0,
              right: 0,
              minHeight: `${minHeight}px`,
              transform: `translateY(${virtual.start}px)`,
            }
          : { minHeight: `${minHeight}px` }
      }
      onClick={onClick}
    >
      {isIndicated && <RowIndicatorBar />}
      {!isPinned && <div className="w-2.5 shrink-0" />}
      {hasChildren ? (
        <ChevronRight
          aria-hidden="true"
          className="chevron-icon absolute top-1/2 h-4 w-4 shrink-0 text-muted-foreground transition-transform duration-200"
          data-open={isOpen ? 'true' : 'false'}
          style={{
            left: `${chevronLeft}px`,
            transform: isOpen ? 'translateY(-50%) rotate(90deg)' : 'translateY(-50%)',
          }}
        />
      ) : (
        !isPinned && <div className="w-6 shrink-0" />
      )}
      <div className={cn(!isPinned && hasChildren && 'ml-6', 'min-w-0 flex-1 overflow-hidden')}>
        {children}
      </div>
    </div>
  );
}

// Tree-table specific AccordionTrigger with level-based positioning.
// Rendered as a <div> via asChild to avoid nesting <button> inside <button>
// (the column content may contain interactive controls like Select).
const AccordionTrigger = React.forwardRef<
  HTMLDivElement,
  Omit<React.ComponentPropsWithoutRef<typeof AccordionPrimitive.Trigger>, 'asChild'> & {
    level?: number;
    isSelected?: boolean;
    isOpen?: boolean;
    isIndicated?: boolean;
  }
>(
  (
    { className, children, level = 0, isOpen, isSelected: _isSelected, isIndicated, ...props },
    ref
  ) => {
    const chevronLeft = 10 + level * 20;

    const chevronAttr = isOpen ? 'true' : 'false';
    const chevronTransform = isOpen ? 'translateY(-50%) rotate(90deg)' : 'translateY(-50%)';

    return (
      <AccordionPrimitive.Header className="w-full relative">
        <AccordionPrimitive.Trigger asChild {...props}>
          <div
            ref={ref}
            className={cn(
              `group flex items-center transition-all text-foreground w-full min-w-0 overflow-hidden px-0 relative outline-none ${rowSurfaceClasses}`,
              className
            )}
            tabIndex={0}
          >
            {isIndicated && <RowIndicatorBar />}
            <div className="w-2.5 shrink-0" />
            <ChevronRight
              className="h-4 w-4 shrink-0 transition-transform duration-200 chevron-icon absolute top-1/2 text-muted-foreground"
              data-open={chevronAttr}
              style={{
                left: `${chevronLeft}px`,
                transform: chevronTransform,
              }}
            />
            <div className="ml-6 flex-1 min-w-0 overflow-hidden">{children}</div>
          </div>
        </AccordionPrimitive.Trigger>
      </AccordionPrimitive.Header>
    );
  }
);
AccordionTrigger.displayName = AccordionPrimitive.Trigger.displayName;

const AccordionContent = React.forwardRef<
  React.ElementRef<typeof AccordionPrimitive.Content>,
  React.ComponentPropsWithoutRef<typeof AccordionPrimitive.Content>
>(({ className, children, ...props }, ref) => (
  <AccordionPrimitive.Content
    ref={ref}
    className={cn(
      'overflow-hidden text-sm transition-all data-[state=closed]:animate-accordion-up data-[state=open]:animate-accordion-down',
      className
    )}
    {...props}
  >
    <div className="pt-0">{children}</div>
  </AccordionPrimitive.Content>
));
AccordionContent.displayName = AccordionPrimitive.Content.displayName;

const TreeIcon = ({
  item,
  isOpen,
  isSelected,
  default: defaultIcon,
}: {
  item: TreeTableDataItem;
  isOpen?: boolean;
  isSelected?: boolean;
  default?: IconComponent;
}) => {
  let Icon: IconComponent | undefined = defaultIcon;
  if (isSelected && item.selectedIcon) {
    Icon = item.selectedIcon;
  } else if (isOpen && item.openIcon) {
    Icon = item.openIcon;
  } else if (item.icon) {
    Icon = item.icon;
  }
  return Icon ? <Icon className="h-4 w-4 shrink-0 mr-2" /> : null;
};

const TreeActions = ({
  children,
  isSelected,
}: {
  children: React.ReactNode;
  isSelected: boolean;
}) => {
  return (
    <div className={cn(isSelected ? 'block' : 'hidden', 'absolute right-3 group-hover:block')}>
      {children}
    </div>
  );
};

function isRowVisible(item: TreeTableDataItem, expandedIds?: ReadonlySet<string>): boolean {
  return (
    item.rowPlacement !== 'hidden' &&
    (item.rowPlacement !== 'attached' || expandedIds === undefined || expandedIds.has(item.id))
  );
}

function getVisibleChildren(
  node: TreeTableDataItem,
  expandedIds?: ReadonlySet<string>
): TreeTableDataItem[] {
  return (node.children ?? []).filter(child => isRowVisible(child, expandedIds));
}

function hasExpandableChildren(node: TreeTableDataItem): boolean {
  return getVisibleChildren(node).some(child => child.rowPlacement !== 'attached');
}

// Tree-table specific TreeNode
const TreeNode = ({
  item,
  handleSelectChange,
  expandedItemIds,
  controlledExpandedIds,
  selectedItemId,
  defaultNodeIcon,
  defaultLeafIcon,
  renderItem,
  onExpandChange,
  highlightedItemIds,
  indicatorItemIds,
  level = 0,
}: {
  item: TreeTableDataItem;
  handleSelectChange: (item: TreeTableDataItem | undefined) => void;
  expandedItemIds: string[];
  /**
   * When provided, the node's expanded state is fully controlled by this set
   * (the parent is the source of truth). Without it, the node manages its own
   * expansion via local state, seeded from `expandedItemIds` once at mount.
   */
  controlledExpandedIds?: Set<string>;
  selectedItemId?: string;
  defaultNodeIcon?: IconComponent;
  defaultLeafIcon?: IconComponent;
  renderItem?: (params: TreeTableRenderItemParams) => React.ReactNode;
  onExpandChange?: (itemId: string, isExpanded: boolean) => void;
  highlightedItemIds?: Set<string>;
  indicatorItemIds?: Set<string>;
  level?: number;
}) => {
  const itemExpanded = (item as { expanded?: boolean }).expanded;
  const shouldExpandByDefault = expandedItemIds.includes(item.id) || itemExpanded === true;
  const [uncontrolledValue, setUncontrolledValue] = useState(
    shouldExpandByDefault ? [item.id] : []
  );
  const isControlled = controlledExpandedIds !== undefined;
  const value = useMemo(
    () =>
      isControlled
        ? controlledExpandedIds.has(item.id) || itemExpanded === true
          ? [item.id]
          : []
        : uncontrolledValue,
    [isControlled, controlledExpandedIds, item.id, itemExpanded, uncontrolledValue]
  );
  const visibleChildren = getVisibleChildren(item, controlledExpandedIds);
  const attachedChildren = visibleChildren.filter(child => child.rowPlacement === 'attached');
  const hasChildren = visibleChildren.some(child => child.rowPlacement !== 'attached');
  const isSelected = selectedItemId === item.id;
  const isOpen = value.includes(item.id);
  const isHighlighted = highlightedItemIds?.has(item.id) ?? false;
  const isIndicated = indicatorItemIds?.has(item.id) ?? false;
  const handleValueChange = useCallback(
    (newValue: string[]) => {
      const wasExpanded = value.includes(item.id);
      const isNowExpanded = newValue.includes(item.id);
      if (!isControlled) {
        setUncontrolledValue(newValue);
      }
      if (wasExpanded !== isNowExpanded) {
        onExpandChange?.(item.id, isNowExpanded);
      }
    },
    [value, item.id, onExpandChange, isControlled]
  );

  return (
    <AccordionPrimitive.Root type="multiple" value={value} onValueChange={handleValueChange}>
      <AccordionPrimitive.Item value={item.id}>
        <AccordionTrigger
          level={level}
          isSelected={isSelected}
          isOpen={isOpen}
          isIndicated={isIndicated}
          className={cn(
            treeVariants(),
            isSelected && selectedTreeVariants(),
            isHighlighted && 'bg-primary/10 hover:bg-primary/10'
          )}
          onClick={() => {
            handleSelectChange(item);
            item.onClick?.();
          }}
        >
          {renderItem ? (
            renderItem({
              item,
              level,
              isLeaf: false,
              isSelected,
              isOpen,
              hasChildren,
            })
          ) : (
            <>
              <TreeIcon
                item={item}
                isSelected={isSelected}
                isOpen={isOpen}
                default={defaultNodeIcon}
              />
              <span className="text-sm truncate text-foreground">{item.name}</span>
              <TreeActions isSelected={isSelected}>{item.actions}</TreeActions>
            </>
          )}
        </AccordionTrigger>
        <AccordionContent>
          <TreeItem
            data={visibleChildren}
            selectedItemId={selectedItemId}
            handleSelectChange={handleSelectChange}
            expandedItemIds={expandedItemIds}
            controlledExpandedIds={controlledExpandedIds}
            defaultLeafIcon={defaultLeafIcon}
            defaultNodeIcon={defaultNodeIcon}
            renderItem={renderItem}
            onExpandChange={onExpandChange}
            highlightedItemIds={highlightedItemIds}
            indicatorItemIds={indicatorItemIds}
            level={level + 1}
          />
        </AccordionContent>
      </AccordionPrimitive.Item>
      {!isOpen && attachedChildren.length > 0 && (
        <TreeItem
          data={attachedChildren}
          selectedItemId={selectedItemId}
          handleSelectChange={handleSelectChange}
          expandedItemIds={expandedItemIds}
          controlledExpandedIds={controlledExpandedIds}
          defaultLeafIcon={defaultLeafIcon}
          defaultNodeIcon={defaultNodeIcon}
          renderItem={renderItem}
          onExpandChange={onExpandChange}
          highlightedItemIds={highlightedItemIds}
          indicatorItemIds={indicatorItemIds}
          level={level + 1}
        />
      )}
    </AccordionPrimitive.Root>
  );
};

// Tree-table specific TreeLeaf with spacing divs
const TreeLeaf = React.forwardRef<
  HTMLDivElement,
  React.HTMLAttributes<HTMLDivElement> & {
    item: TreeTableDataItem;
    level: number;
    selectedItemId?: string;
    handleSelectChange: (item: TreeTableDataItem | undefined) => void;
    defaultLeafIcon?: IconComponent;
    renderItem?: (params: TreeTableRenderItemParams) => React.ReactNode;
    highlightedItemIds?: Set<string>;
    indicatorItemIds?: Set<string>;
  }
>(
  (
    {
      className,
      item,
      level,
      selectedItemId,
      handleSelectChange,
      defaultLeafIcon,
      renderItem,
      highlightedItemIds,
      indicatorItemIds,
      ...props
    },
    ref
  ) => {
    const isSelected = selectedItemId === item.id;
    const isHighlighted = highlightedItemIds?.has(item.id) ?? false;
    const isIndicated = indicatorItemIds?.has(item.id) ?? false;

    return (
      <div
        ref={ref}
        className={cn(
          `flex text-left items-center before:right-1 text-foreground w-full min-w-0 px-0 relative outline-none ${rowSurfaceClasses}`,
          treeVariants(),
          className,
          isSelected && selectedTreeVariants(),
          isHighlighted && 'bg-primary/10 hover:bg-primary/10',
          item.disabled && 'opacity-50 cursor-not-allowed pointer-events-none'
        )}
        onClick={() => {
          if (item.disabled) {
            return;
          }
          handleSelectChange(item);
          item.onClick?.();
        }}
        {...props}
      >
        {isIndicated && <RowIndicatorBar />}
        {renderItem ? (
          <>
            <div className="w-2.5 shrink-0" />
            <div className="w-6 shrink-0" />
            <div className="flex-1 min-w-0 overflow-hidden">
              {renderItem({
                item,
                level,
                isLeaf: true,
                isSelected,
                hasChildren: false,
              })}
            </div>
          </>
        ) : (
          <>
            <TreeIcon item={item} isSelected={isSelected} default={defaultLeafIcon} />
            <span className="flex-grow text-sm truncate text-foreground">{item.name}</span>
            <TreeActions isSelected={isSelected && !item.disabled}>{item.actions}</TreeActions>
          </>
        )}
      </div>
    );
  }
);
TreeLeaf.displayName = 'TreeLeaf';

// Tree-table specific TreeItem that uses custom TreeNode and TreeLeaf
type TreeItemProps = {
  data: TreeTableDataItem[] | TreeTableDataItem;
  selectedItemId?: string;
  handleSelectChange: (item: TreeTableDataItem | undefined) => void;
  expandedItemIds: string[];
  controlledExpandedIds?: Set<string>;
  defaultNodeIcon?: IconComponent;
  defaultLeafIcon?: IconComponent;
  renderItem?: (params: TreeTableRenderItemParams) => React.ReactNode;
  onExpandChange?: (itemId: string, isExpanded: boolean) => void;
  highlightedItemIds?: Set<string>;
  indicatorItemIds?: Set<string>;
  level?: number;
  className?: string;
};

const TreeItem = React.forwardRef<HTMLDivElement, TreeItemProps>(
  (
    {
      className,
      data,
      selectedItemId,
      handleSelectChange,
      expandedItemIds,
      controlledExpandedIds,
      defaultNodeIcon,
      defaultLeafIcon,
      renderItem,
      onExpandChange,
      highlightedItemIds,
      indicatorItemIds,
      level,
      ...props
    },
    ref
  ) => {
    if (!(data instanceof Array)) {
      data = [data];
    }
    const visibleItems = data.filter(item => isRowVisible(item, controlledExpandedIds));
    return (
      <div ref={ref} role="tree" className={className} {...props}>
        <ul>
          {visibleItems.map(item => {
            const visibleChildren = getVisibleChildren(item, controlledExpandedIds);
            const attachedChildren = visibleChildren.filter(
              child => child.rowPlacement === 'attached'
            );
            const hasChildren = visibleChildren.some(child => child.rowPlacement !== 'attached');
            return (
              <li key={item.id}>
                {hasChildren ? (
                  <TreeNode
                    item={item}
                    level={level ?? 0}
                    selectedItemId={selectedItemId}
                    expandedItemIds={expandedItemIds}
                    controlledExpandedIds={controlledExpandedIds}
                    handleSelectChange={handleSelectChange}
                    defaultNodeIcon={defaultNodeIcon}
                    defaultLeafIcon={defaultLeafIcon}
                    renderItem={renderItem}
                    onExpandChange={onExpandChange}
                    highlightedItemIds={highlightedItemIds}
                    indicatorItemIds={indicatorItemIds}
                  />
                ) : (
                  <>
                    <TreeLeaf
                      item={item}
                      level={level ?? 0}
                      selectedItemId={selectedItemId}
                      handleSelectChange={handleSelectChange}
                      defaultLeafIcon={defaultLeafIcon}
                      renderItem={renderItem}
                      highlightedItemIds={highlightedItemIds}
                      indicatorItemIds={indicatorItemIds}
                    />
                    {attachedChildren.length > 0 && (
                      <TreeItem
                        data={attachedChildren}
                        selectedItemId={selectedItemId}
                        handleSelectChange={handleSelectChange}
                        expandedItemIds={expandedItemIds}
                        controlledExpandedIds={controlledExpandedIds}
                        defaultLeafIcon={defaultLeafIcon}
                        defaultNodeIcon={defaultNodeIcon}
                        renderItem={renderItem}
                        onExpandChange={onExpandChange}
                        highlightedItemIds={highlightedItemIds}
                        indicatorItemIds={indicatorItemIds}
                        level={(level ?? 0) + 1}
                      />
                    )}
                  </>
                )}
              </li>
            );
          })}
        </ul>
      </div>
    );
  }
);
TreeItem.displayName = 'TreeItem';

// Tree-table specific TreeView that uses custom TreeItem
type TreeViewProps = React.HTMLAttributes<HTMLDivElement> & {
  data: TreeTableDataItem[] | TreeTableDataItem;
  initialSelectedItemId?: string;
  onSelectChange?: (item: TreeTableDataItem | undefined) => void;
  onExpandChange?: (itemId: string, isExpanded: boolean) => void;
  expandAll?: boolean;
  defaultNodeIcon?: IconComponent;
  defaultLeafIcon?: IconComponent;
  renderItem?: (params: TreeTableRenderItemParams) => React.ReactNode;
  highlightedItemIds?: Set<string>;
  /**
   * Rows in this set render a left accent bar — a lighter-weight indicator for
   * relations that update frequently (e.g. hovering a query plan operator).
   */
  indicatorItemIds?: Set<string>;
  /**
   * Required when `virtualized` is true: the scroll container whose `scrollTop`
   * and `clientHeight` drive the visible row window.
   */
  scrollContainerRef?: React.RefObject<HTMLDivElement | null>;
  /**
   * When provided, takes over expansion state for the whole tree. Pair with
   * `onExpandChange` to keep this set in sync with user interactions.
   */
  controlledExpandedIds?: Set<string>;
  /**
   * When true, the tree renders as a flat virtualized list driven by the
   * supplied `scrollContainerRef`. When false (default), it renders as a
   * recursive accordion that mounts every row at once.
   */
  virtualized?: boolean;
  /**
   * Estimated row height in pixels. Used by the virtualized renderer to
   * compute the visible window and the spacer heights. Should match the
   * actual rendered row height as closely as possible.
   */
  rowHeight?: number;
  /** Optional per-row height override for compact or expanded row types. */
  getRowHeight?: (item: TreeTableDataItem) => number;
  /**
   * Number of extra rows to render above and below the visible window so
   * scrolling doesn't reveal blank space before the next render. Only used
   * when `virtualized` is true.
   */
  overscanRows?: number;
};

// Timeline rows render at ~75px; keep virtualization estimate aligned with actual row height.
const DEFAULT_TREE_ROW_HEIGHT = 75;
const DEFAULT_TREE_OVERSCAN_ROWS = 4;
const EMPTY_EXPANDED_IDS = new Set<string>();

function normalizeTreeData(data: TreeTableDataItem[] | TreeTableDataItem): TreeTableDataItem[] {
  return data instanceof Array ? data : [data];
}

function collectInitialExpandedIds(
  items: TreeTableDataItem[],
  targetId: string | undefined,
  expandAll: boolean | undefined
): Set<string> {
  const ids = new Set<string>();
  if (expandAll) {
    const walkAll = (nodes: TreeTableDataItem[]) => {
      for (const node of nodes) {
        if (node.rowPlacement === 'hidden') {
          continue;
        }
        const visibleChildren = getVisibleChildren(node);
        if (hasExpandableChildren(node)) {
          ids.add(node.id);
        }
        if (visibleChildren.length) {
          walkAll(visibleChildren);
        }
      }
    };
    walkAll(items);
    return ids;
  }

  if (!targetId) {
    return ids;
  }

  const walkPath = (nodes: TreeTableDataItem[]): boolean => {
    for (const node of nodes) {
      if (node.rowPlacement === 'hidden') {
        continue;
      }
      if (node.id === targetId) {
        return true;
      }
      const visibleChildren = getVisibleChildren(node);
      for (const child of visibleChildren) {
        if (walkPath([child])) {
          if (child.rowPlacement !== 'attached') {
            ids.add(node.id);
          }
          return true;
        }
      }
    }
    return false;
  };

  walkPath(items);
  return ids;
}

function flattenVisibleRows(
  items: TreeTableDataItem[],
  expandedIds: Set<string>,
  attachedExpandedIds?: ReadonlySet<string>,
  initialLevel = 0
): FlatTreeRow[] {
  const rows: FlatTreeRow[] = [];
  const walk = (nodes: TreeTableDataItem[], level: number) => {
    for (const node of nodes) {
      if (!isRowVisible(node, attachedExpandedIds)) {
        continue;
      }
      const visibleChildren = getVisibleChildren(node, attachedExpandedIds);
      const hasChildren = visibleChildren.some(child => child.rowPlacement !== 'attached');
      const isOpen = hasChildren && expandedIds.has(node.id);
      rows.push({ item: node, level, hasChildren, isOpen });
      for (const child of visibleChildren) {
        if (isOpen || child.rowPlacement === 'attached') {
          walk([child], level + 1);
        }
      }
    }
  };
  walk(items, initialLevel);
  return rows;
}

function flattenPinnedRows(item: TreeTableDataItem, expandedIds: Set<string>): FlatTreeRow[] {
  return [
    { item, level: 0, hasChildren: false, isOpen: false },
    ...flattenVisibleRows(item.children ?? [], expandedIds, expandedIds, 1),
  ];
}

const VirtualizedTreeView = React.forwardRef<HTMLDivElement, TreeViewProps>(
  (
    {
      data,
      initialSelectedItemId,
      onSelectChange,
      onExpandChange,
      expandAll,
      defaultLeafIcon: _defaultLeafIcon,
      defaultNodeIcon: _defaultNodeIcon,
      className,
      renderItem,
      highlightedItemIds,
      indicatorItemIds,
      scrollContainerRef,
      controlledExpandedIds,
      virtualized: _virtualized,
      rowHeight = DEFAULT_TREE_ROW_HEIGHT,
      getRowHeight,
      overscanRows = DEFAULT_TREE_OVERSCAN_ROWS,
      ...props
    },
    ref
  ) => {
    const normalizedData = useMemo(() => normalizeTreeData(data), [data]);
    const [selectedItemId, setSelectedItemId] = useState<string | undefined>(initialSelectedItemId);
    const [expandedIds, setExpandedIds] = useState<Set<string>>(() =>
      collectInitialExpandedIds(normalizedData, initialSelectedItemId, expandAll)
    );

    const handleSelectChange = useCallback(
      (item: TreeTableDataItem | undefined) => {
        setSelectedItemId(item?.id);
        if (onSelectChange) {
          onSelectChange(item);
        }
      },
      [onSelectChange]
    );

    const initialExpandedIds = useMemo(
      () => collectInitialExpandedIds(normalizedData, initialSelectedItemId, expandAll),
      [normalizedData, initialSelectedItemId, expandAll]
    );

    useEffect(() => {
      setExpandedIds(initialExpandedIds);
    }, [initialExpandedIds]);

    const effectiveExpandedIds = controlledExpandedIds ?? expandedIds;
    const isControlled = controlledExpandedIds !== undefined;

    const visibleRows = useMemo(
      () => flattenVisibleRows(normalizedData, effectiveExpandedIds, controlledExpandedIds),
      [normalizedData, effectiveExpandedIds, controlledExpandedIds]
    );

    // Key measurements by item id so cached sizes survive expand/collapse reorderings.
    const rowVirtualizer = useVirtualizer({
      count: visibleRows.length,
      getScrollElement: () => scrollContainerRef?.current ?? null,
      estimateSize: index => {
        const item = visibleRows[index]?.item;
        return item && getRowHeight ? getRowHeight(item) : rowHeight;
      },
      overscan: overscanRows,
      getItemKey: index => visibleRows[index]?.item.id ?? index,
    });

    // A row that is already on screen is only re-measured when the browser reports a resize,
    // which is a frame late, so the rows below would sit in the wrong place for that frame. When
    // a row's height is about to change, read its real height now, before anything is painted.
    const containerRef = useRef<HTMLDivElement>(null);
    const expectedHeightsRef = useRef(new Map<string, number>());
    useLayoutEffect(() => {
      const previous = expectedHeightsRef.current;
      const next = new Map<string, number>();
      visibleRows.forEach(({ item }, index) => {
        const expected = getRowHeight ? getRowHeight(item) : rowHeight;
        next.set(item.id, expected);
        const before = previous.get(item.id);
        if (before === undefined || before === expected) {
          return;
        }
        const element = containerRef.current?.querySelector<HTMLElement>(`[data-index="${index}"]`);
        rowVirtualizer.resizeItem(index, element?.offsetHeight ?? expected);
      });
      expectedHeightsRef.current = next;
    }, [visibleRows, getRowHeight, rowHeight, rowVirtualizer]);

    const virtualItems = rowVirtualizer.getVirtualItems();

    return (
      <div
        ref={containerRef}
        className={cn('overflow-hidden relative bg-transparent w-full min-w-0', className)}
      >
        {/* Total-height sentinel tells the scroll container the real content height */}
        <div
          ref={ref}
          role="tree"
          style={{ height: `${rowVirtualizer.getTotalSize()}px`, position: 'relative' }}
          {...props}
        >
          {virtualItems.map(virtualRow => {
            const { item, level, hasChildren, isOpen } = visibleRows[virtualRow.index]!;
            const isSelected = selectedItemId === item.id;
            const isHighlighted = highlightedItemIds?.has(item.id) ?? false;
            const isIndicated = indicatorItemIds?.has(item.id) ?? false;
            const chevronLeft = 10 + level * 20;
            const currentRowHeight = getRowHeight?.(item) ?? rowHeight;

            return (
              <TreeTableRow
                key={item.id}
                item={item}
                hasChildren={hasChildren}
                isOpen={isOpen}
                isSelected={isSelected}
                isHighlighted={isHighlighted}
                isIndicated={isIndicated}
                minHeight={currentRowHeight}
                chevronLeft={chevronLeft}
                virtual={{
                  index: virtualRow.index,
                  start: virtualRow.start,
                  measureElement: rowVirtualizer.measureElement,
                }}
                onClick={() => {
                  if (item.disabled) {
                    return;
                  }
                  handleSelectChange(item);
                  if (hasChildren) {
                    const nextIsOpen = !isOpen;
                    if (!isControlled) {
                      setExpandedIds(prev => {
                        const next = new Set(prev);
                        if (nextIsOpen) {
                          next.add(item.id);
                        } else {
                          next.delete(item.id);
                        }
                        return next;
                      });
                    }
                    onExpandChange?.(item.id, nextIsOpen);
                  }
                  item.onClick?.();
                }}
              >
                {renderItem
                  ? renderItem({
                      item,
                      level,
                      isLeaf: !hasChildren,
                      isSelected,
                      isOpen,
                      hasChildren,
                    })
                  : null}
              </TreeTableRow>
            );
          })}
        </div>
      </div>
    );
  }
);
VirtualizedTreeView.displayName = 'VirtualizedTreeView';

const RecursiveTreeView = React.forwardRef<HTMLDivElement, TreeViewProps>(
  (
    {
      data,
      initialSelectedItemId,
      onSelectChange,
      onExpandChange,
      expandAll,
      defaultLeafIcon,
      defaultNodeIcon,
      className,
      renderItem,
      highlightedItemIds,
      indicatorItemIds,
      controlledExpandedIds,
      // Virtualization-only props are not used here but should not leak onto
      // the underlying DOM via {...props}.
      scrollContainerRef: _scrollContainerRef,
      virtualized: _virtualized,
      rowHeight: _rowHeight,
      getRowHeight: _getRowHeight,
      overscanRows: _overscanRows,
      ...props
    },
    ref
  ) => {
    const normalizedData = useMemo(() => normalizeTreeData(data), [data]);
    const [selectedItemId, setSelectedItemId] = useState<string | undefined>(initialSelectedItemId);

    const expandedItemIdsArray = useMemo(
      () => Array.from(collectInitialExpandedIds(normalizedData, initialSelectedItemId, expandAll)),
      [normalizedData, initialSelectedItemId, expandAll]
    );

    const handleSelectChange = useCallback(
      (item: TreeTableDataItem | undefined) => {
        setSelectedItemId(item?.id);
        onSelectChange?.(item);
      },
      [onSelectChange]
    );

    return (
      <div className={cn('overflow-hidden relative bg-transparent w-full min-w-0', className)}>
        <TreeItem
          ref={ref}
          data={normalizedData}
          selectedItemId={selectedItemId}
          handleSelectChange={handleSelectChange}
          expandedItemIds={expandedItemIdsArray}
          controlledExpandedIds={controlledExpandedIds}
          defaultLeafIcon={defaultLeafIcon}
          defaultNodeIcon={defaultNodeIcon}
          renderItem={renderItem}
          onExpandChange={onExpandChange}
          highlightedItemIds={highlightedItemIds}
          indicatorItemIds={indicatorItemIds}
          {...props}
        />
      </div>
    );
  }
);
RecursiveTreeView.displayName = 'RecursiveTreeView';

const TreeView = React.forwardRef<HTMLDivElement, TreeViewProps>((props, ref) => {
  if (props.virtualized) {
    return <VirtualizedTreeView ref={ref} {...props} />;
  }
  return <RecursiveTreeView ref={ref} {...props} />;
});
TreeView.displayName = 'TreeView';

export type ColumnComponent<I> = ({
  item,
  level,
  isSelected,
  isPinned,
}: {
  item: I;
  level: number;
  isSelected: boolean;
  /** True when the row is drawn in the pinned section instead of the tree. */
  isPinned?: boolean;
}) => React.ReactNode;

export type Column<I> = {
  key: string;
  label: string;
  widthIndex: number;
  isFirst?: boolean;
  render: ColumnComponent<I>;
  /** Optional content to render as the primary header row for this column */
  headerContent?: React.ReactNode;
  /** Optional content to render in a sub-header row below the header */
  subHeaderContent?: React.ReactNode;
};

type TreeTableCellsProps<I extends TreeTableDataItem> = {
  item: I;
  level: number;
  hasChildren: boolean;
  isSelected: boolean;
  isPinned: boolean;
  columns: Column<I>[];
  rowStyle: React.CSSProperties;
  indentPerLevel: number;
  firstColumnBodyWidth: number;
  dragArea?: PinnedRowDragArea;
};

function TreeTableCells<I extends TreeTableDataItem>({
  item,
  level,
  hasChildren,
  isSelected,
  isPinned,
  columns,
  rowStyle,
  indentPerLevel,
  firstColumnBodyWidth,
  dragArea,
}: TreeTableCellsProps<I>) {
  const firstCellPaddingLeft = Math.max(
    Math.min(level * indentPerLevel, Math.max(firstColumnBodyWidth - 12, 0)),
    0
  );

  return (
    <div className="grid text-sm text-foreground" style={rowStyle}>
      {columns.map(column => {
        if (column.isFirst) {
          return (
            <div
              key={column.key}
              data-tree-info-cell=""
              ref={dragArea?.ref as React.Ref<HTMLDivElement> | undefined}
              {...dragArea?.attributes}
              {...dragArea?.listeners}
              className={cn(
                'group/info flex min-w-0 items-center overflow-hidden pr-1',
                !dragArea && (hasChildren ? 'cursor-pointer' : 'cursor-default'),
                dragArea && (dragArea.isDragging ? 'cursor-grabbing' : 'cursor-grab')
              )}
              style={{ paddingLeft: `${firstCellPaddingLeft}px`, paddingRight: '6px' }}
            >
              <span className="flex-1 truncate text-left text-sm text-foreground">
                {column.render({ item, level, isSelected, isPinned })}
              </span>
            </div>
          );
        }

        return (
          <div
            key={column.key}
            className="min-w-0 text-left text-xs text-muted-foreground overflow-hidden text-ellipsis whitespace-nowrap"
          >
            {column.render({ item, level, isSelected, isPinned })}
          </div>
        );
      })}
    </div>
  );
}

type PinnedTreeRowsProps<I extends TreeTableDataItem> = {
  item: I;
  dragArea?: PinnedRowDragArea;
  expandedIds: Set<string>;
  columns: Column<I>[];
  rowStyle: React.CSSProperties;
  indentPerLevel: number;
  firstColumnBodyWidth: number;
  defaultRowHeight: number;
  getRowHeight?: (item: TreeTableDataItem) => number;
  onExpandChange?: (itemId: string, isExpanded: boolean) => void;
};

function PinnedTreeRows<I extends TreeTableDataItem>({
  item,
  dragArea,
  expandedIds,
  columns,
  rowStyle,
  indentPerLevel,
  firstColumnBodyWidth,
  defaultRowHeight,
  getRowHeight,
  onExpandChange,
}: PinnedTreeRowsProps<I>) {
  const rows = flattenPinnedRows(item, expandedIds);

  return (
    <div className="flex min-w-0 flex-1 flex-col">
      {rows.map((row, index) => {
        const isRoot = index === 0;
        const chevronLeft = Math.min(
          row.level * indentPerLevel,
          Math.max(firstColumnBodyWidth - 12, 0)
        );
        return (
          <TreeTableRow
            key={row.item.id}
            item={row.item}
            hasChildren={row.hasChildren}
            isOpen={row.isOpen}
            isPinned
            minHeight={getRowHeight?.(row.item) ?? defaultRowHeight}
            chevronLeft={chevronLeft}
            onClick={
              !isRoot && row.hasChildren
                ? () => onExpandChange?.(row.item.id, !row.isOpen)
                : undefined
            }
          >
            <TreeTableCells
              item={row.item as I}
              level={row.level}
              hasChildren={row.hasChildren}
              isSelected={false}
              isPinned
              columns={columns}
              rowStyle={rowStyle}
              indentPerLevel={indentPerLevel}
              firstColumnBodyWidth={firstColumnBodyWidth}
              dragArea={isRoot ? dragArea : undefined}
            />
          </TreeTableRow>
        );
      })}
    </div>
  );
}

const useIsomorphicLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

export type ColumnWidth = number | 'auto';
const DEFAULT_COLUMN_WIDTHS: ColumnWidth[] = [280, 500];

export interface PinnedSectionToggleProps {
  pinnedCount: number;
  hiddenCount?: number;
  isCollapsed: boolean;
  onToggle?: () => void;
  /** Shows a "Clear pins" button beside the toggle; leave out to hide it. */
  onClear?: () => void;
}

export function PinnedSectionToggle({
  pinnedCount,
  hiddenCount = 0,
  isCollapsed,
  onToggle,
  onClear,
}: PinnedSectionToggleProps) {
  return (
    <div className="flex items-center">
      <Button
        variant="ghost"
        size="xs"
        className={cn(
          'h-7 justify-start rounded-none px-2 font-semibold text-muted-foreground hover:bg-transparent',
          onClear ? 'min-w-0' : 'w-full'
        )}
        aria-expanded={!isCollapsed}
        onClick={onToggle}
      >
        <ChevronRight
          aria-hidden="true"
          className={cn('transition-transform', !isCollapsed && 'rotate-90')}
        />
        <span>Pinned ({pinnedCount})</span>
        {hiddenCount > 0 && <span className="font-normal">{hiddenCount} hidden by filter</span>}
      </Button>
      {onClear && (
        <Button
          variant="ghost"
          size="xs"
          className="ml-3 mr-2 h-7 shrink-0 cursor-pointer rounded-none px-2 font-semibold text-muted-foreground hover:bg-transparent"
          onClick={onClear}
        >
          Clear pins
        </Button>
      )}
    </div>
  );
}

/** Resizable tree table with sticky headers, column drag-to-resize, and custom row rendering. */
export function TreeTable<I extends TreeTableDataItem>({
  data,
  columns,
  columnWidths = DEFAULT_COLUMN_WIDTHS,
  pinnedItems,
  hiddenPinnedCount = 0,
  isPinnedCollapsed = false,
  onTogglePinnedCollapsed,
  hidePinnedToggle = false,
  onClearPinned,
  onReorderPinned,
  onColumnWidthsChange,
  ...treeViewProps
}: {
  data: I[];
  columns: Column<I>[];
  /**
   * Column widths. Read as the starting widths, and again whenever the array changes, so
   * several tables can share one set of widths.
   */
  columnWidths?: ColumnWidth[];
  /** Called when the user drags a column edge, so the widths can be shared with other tables. */
  onColumnWidthsChange?: (widths: ColumnWidth[]) => void;
  /** Rows to show in a sticky section above the tree, in the order given. A pinned row's children are drawn beneath it and move with it. */
  pinnedItems?: I[];
  /** Pinned rows a filter has hidden; only used to explain why they are missing. */
  hiddenPinnedCount?: number;
  isPinnedCollapsed?: boolean;
  onTogglePinnedCollapsed?: () => void;
  hidePinnedToggle?: boolean;
  /** Shows a "Clear pins" button in the pinned header; leave out to hide it. */
  onClearPinned?: () => void;
  /** Called when a pinned row is dragged onto another, with the dragged id then the target id. */
  onReorderPinned?: (activeId: string, overId: string) => void;
} & TreeViewProps) {
  const [currentColumnWidths, setCurrentColumnWidthsState] = useState<ColumnWidth[]>(columnWidths);
  const [hasUserResized, setHasUserResized] = useState(false);

  // Follow width changes made elsewhere (e.g. a sibling table sharing these widths).
  // Compared by value, since callers often pass a fresh array literal each render.
  const columnWidthsKey = columnWidths.join(',');
  const isFirstWidthSync = useRef(true);
  useEffect(() => {
    if (isFirstWidthSync.current) {
      isFirstWidthSync.current = false;
      return;
    }
    setCurrentColumnWidthsState(columnWidths);
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [columnWidthsKey]);

  const setCurrentColumnWidths = (next: ColumnWidth[]) => {
    setCurrentColumnWidthsState(next);
    onColumnWidthsChange?.(next);
  };

  const scrollContainerRef = useRef<HTMLDivElement>(null);
  const [containerWidth, setContainerWidth] = useState(0);
  const [isLayoutReady, setIsLayoutReady] = useState(false);

  // Calculate total width of fixed columns only ('auto' columns are flexible)
  const totalFixedWidth = currentColumnWidths.reduce<number>(
    (sum, w) => sum + (typeof w === 'number' ? w : 0),
    0
  );

  useIsomorphicLayoutEffect(() => {
    const node = scrollContainerRef.current;
    if (!node) {
      return;
    }

    const updateWidth = () => {
      // clientWidth excludes classic scrollbar gutters from the content budget.
      const next = node.clientWidth;
      setContainerWidth(next);
      if (!isLayoutReady) {
        setIsLayoutReady(true);
      }
    };

    updateWidth();

    if (typeof ResizeObserver === 'undefined') {
      window.addEventListener('resize', updateWidth);
      return () => window.removeEventListener('resize', updateWidth);
    }

    const observer = new ResizeObserver(entries => {
      if (entries[0]) {
        // clientWidth rounds up, so a fractional layout width would make the
        // content a fraction of a pixel too wide and show a scrollbar that
        // cannot move. Floor the exact content-box width instead.
        setContainerWidth(Math.floor(entries[0].contentRect.width));
        if (!isLayoutReady) {
          setIsLayoutReady(true);
        }
      }
    });

    observer.observe(node);
    return () => observer.disconnect();
  }, [isLayoutReady]);

  const baseContainerWidth = containerWidth || 0;
  const hasAutoColumns = currentColumnWidths.some(w => w === 'auto');
  const effectiveWidth = useMemo(() => {
    // If we have auto columns, use container width; otherwise use max of fixed total and container
    return hasAutoColumns ? baseContainerWidth : Math.max(totalFixedWidth, baseContainerWidth);
  }, [baseContainerWidth, totalFixedWidth, hasAutoColumns]);

  const displayColumnWidths = useMemo((): ColumnWidth[] => {
    // If there are auto columns, keep them as 'auto'
    if (hasAutoColumns) {
      return currentColumnWidths;
    }

    // No auto columns: distribute extra width to last column
    const extraWidth = Math.max(baseContainerWidth - totalFixedWidth, 0);
    if (extraWidth <= 0) {
      return currentColumnWidths;
    }

    const next = [...currentColumnWidths];
    const fillIndex = next.length - 1;
    if (fillIndex >= 0 && typeof next[fillIndex] === 'number') {
      next[fillIndex] = (next[fillIndex] as number) + extraWidth;
    }
    return next;
  }, [currentColumnWidths, baseContainerWidth, totalFixedWidth, hasAutoColumns]);

  const leftSpacing = 10;
  const chevronSpace = 24;
  const totalLeftSpacing = leftSpacing + chevronSpace;
  const indentPerLevel = 20;

  const firstColWidth = displayColumnWidths[0];
  const firstColumnBodyWidth =
    firstColWidth === 'auto' ? 200 : Math.max((firstColWidth ?? 0) - totalLeftSpacing, 0);
  const renderItemTotalWidth = Math.max(effectiveWidth - totalLeftSpacing, 0);

  const columnLayoutWidths = useMemo(
    (): ColumnWidth[] =>
      displayColumnWidths.map((width, index) => {
        if (width === 'auto') {
          return 'auto';
        }
        return index === 0 ? Math.max(width - totalLeftSpacing, 0) : width;
      }),
    [displayColumnWidths, totalLeftSpacing]
  );

  const gridTemplateColumns = useMemo(
    () => columnLayoutWidths.map(width => (width === 'auto' ? '1fr' : `${width}px`)).join(' '),
    [columnLayoutWidths]
  );

  const rowStyle = useMemo(
    () =>
      ({
        width: `${renderItemTotalWidth}px`,
        minWidth: `${renderItemTotalWidth}px`,
        gridTemplateColumns,
      }) satisfies React.CSSProperties,
    [renderItemTotalWidth, gridTemplateColumns]
  );

  const renderItem = ({ item, level, isSelected, hasChildren }: TreeTableRenderItemParams) => (
    <TreeTableCells
      item={item as I}
      level={level}
      hasChildren={hasChildren}
      isSelected={isSelected}
      isPinned={false}
      columns={columns}
      rowStyle={rowStyle}
      indentPerLevel={indentPerLevel}
      firstColumnBodyWidth={firstColumnBodyWidth}
    />
  );

  const pinnedRowHeight = treeViewProps.rowHeight ?? DEFAULT_TREE_ROW_HEIGHT;
  const pinnedCount = pinnedItems?.length ?? 0;
  const showPinnedSection = pinnedCount > 0 || hiddenPinnedCount > 0;

  const handleColumnResizeStart = (index: number, e: React.MouseEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.stopPropagation();
    if (currentColumnWidths[index] === 'auto') {
      return;
    }
    const startX = e.clientX;
    const initialWidths = hasUserResized ? currentColumnWidths : displayColumnWidths;
    const startWidths = [...initialWidths];
    const minWidth = 80;
    const onMouseMove = (moveEvent: MouseEvent) => {
      const delta = moveEvent.clientX - startX;
      const next = [...startWidths];
      const currentWidth = startWidths[index];
      if (currentWidth === 'auto') {
        return;
      }
      let newLeft = currentWidth + delta;
      if (newLeft < minWidth) {
        newLeft = minWidth;
      }
      next[index] = newLeft;
      setCurrentColumnWidths(next);
      if (index !== columns.length - 1) {
        setHasUserResized(true);
      }
    };
    const onMouseUp = () => {
      window.removeEventListener('mousemove', onMouseMove);
      window.removeEventListener('mouseup', onMouseUp);
    };
    window.addEventListener('mousemove', onMouseMove);
    window.addEventListener('mouseup', onMouseUp);
  };

  return (
    <div className="h-full w-full min-w-0 select-none">
      <div
        className={cn(
          'h-full min-w-0 bg-transparent transition-opacity duration-100 ease-out',
          isLayoutReady ? 'opacity-100' : 'opacity-0'
        )}
      >
        <ThinScroll
          ref={scrollContainerRef}
          data-tree-table-scroller
          orientation="both"
          className="w-full min-w-0 max-h-full overscroll-none"
        >
          <div style={{ minWidth: `${effectiveWidth}px` }}>
            {/* Sticky header container */}
            <div
              className="bg-background"
              style={{
                width: `${effectiveWidth}px`,
                minWidth: `${effectiveWidth}px`,
                position: 'sticky',
                top: 0,
                zIndex: 10,
              }}
            >
              {/* Header row */}
              {columns.some(col => col.headerContent) && (
                <div
                  className="flex bg-background shadow-md relative z-[1]"
                  style={{ width: `${effectiveWidth}px`, minWidth: `${effectiveWidth}px` }}
                >
                  <div className="shrink-0" style={{ width: `${leftSpacing}px` }} />
                  <div className="shrink-0" style={{ width: `${chevronSpace}px` }} />
                  {columns.map((column, index) => {
                    const columnWidth = columnLayoutWidths[column.widthIndex];
                    const isAutoColumn = columnWidth === 'auto';
                    const isNotLast = index < columns.length - 1;
                    return (
                      <div
                        className={cn('overflow-hidden relative', {
                          'shrink-0': !isAutoColumn,
                        })}
                        key={`header-${column.key}`}
                        style={isAutoColumn ? { flex: 1, minWidth: 0 } : { width: columnWidth }}
                      >
                        {column.headerContent}
                        {isNotLast && !isAutoColumn && (
                          <div
                            className="absolute top-0 bottom-0 flex w-6 cursor-col-resize items-center justify-center group/resize"
                            style={{ right: '-2px' }}
                            onMouseDown={e => handleColumnResizeStart(index, e)}
                          >
                            <div className="h-6 w-px rounded-full bg-muted-foreground/40 transition-all group-hover/resize:h-8 group-hover/resize:bg-muted-foreground/80" />
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
              {/* Sub-header row */}
              {columns.some(col => col.subHeaderContent) && (
                <div
                  className="flex bg-background pt-[10px]"
                  style={{ width: `${effectiveWidth}px`, minWidth: `${effectiveWidth}px` }}
                >
                  <div className="shrink-0" style={{ width: `${leftSpacing}px` }} />
                  <div className="shrink-0" style={{ width: `${chevronSpace}px` }} />
                  {columns.map(column => {
                    const columnWidth = columnLayoutWidths[column.widthIndex];
                    const isAutoColumn = columnWidth === 'auto';
                    return (
                      <div
                        className={cn('overflow-hidden', !isAutoColumn && 'shrink-0')}
                        key={`subheader-${column.key}`}
                        style={isAutoColumn ? { flex: 1, minWidth: 0 } : { width: columnWidth }}
                      >
                        {column.subHeaderContent}
                      </div>
                    );
                  })}
                </div>
              )}
              {showPinnedSection && (
                <section aria-label="Pinned rows" className="pb-4">
                  {!hidePinnedToggle && (
                    <PinnedSectionToggle
                      pinnedCount={pinnedCount}
                      hiddenCount={hiddenPinnedCount}
                      isCollapsed={isPinnedCollapsed}
                      onToggle={onTogglePinnedCollapsed}
                      onClear={onClearPinned}
                    />
                  )}
                  {!isPinnedCollapsed && pinnedCount > 0 && (
                    <PinnedRowList
                      items={pinnedItems ?? []}
                      rowMinHeight={pinnedRowHeight}
                      rowPaddingLeft={totalLeftSpacing}
                      scrollRef={scrollContainerRef}
                      virtualized={treeViewProps.virtualized}
                      overscanRows={treeViewProps.overscanRows}
                      renderRow={(item, dragArea) => (
                        <PinnedTreeRows
                          item={item}
                          dragArea={dragArea}
                          expandedIds={treeViewProps.controlledExpandedIds ?? EMPTY_EXPANDED_IDS}
                          columns={columns}
                          rowStyle={rowStyle}
                          indentPerLevel={indentPerLevel}
                          firstColumnBodyWidth={firstColumnBodyWidth}
                          defaultRowHeight={pinnedRowHeight}
                          getRowHeight={treeViewProps.getRowHeight}
                          onExpandChange={treeViewProps.onExpandChange}
                        />
                      )}
                      onReorder={onReorderPinned}
                    />
                  )}
                </section>
              )}
            </div>
            <div style={{ width: `${effectiveWidth}px`, minWidth: `${effectiveWidth}px` }}>
              <TreeView
                data={data}
                renderItem={renderItem}
                scrollContainerRef={scrollContainerRef}
                {...treeViewProps}
              />
            </div>
          </div>
        </ThinScroll>
      </div>
    </div>
  );
}

export { TreeView };
