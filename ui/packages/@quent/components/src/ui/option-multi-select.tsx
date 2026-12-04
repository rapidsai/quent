// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useCallback, useMemo, useState } from 'react';
import { Check, ChevronDown, Search, X } from 'lucide-react';
import { cn } from '@quent/utils';
import { Badge } from './badge';
import { Button } from './button';
import { Input } from './input';
import { Popover, PopoverContent, PopoverTrigger } from './popover';
import { SelectedItemList } from './selected-item-list';
import { TruncatedBadgeList } from './truncated-badge-list';
import { useDragReorder, type DragReorderPosition } from './use-drag-reorder';

export interface OptionMultiSelectOption {
  value: string;
  label?: string;
  title?: string;
  description?: string;
}

interface OptionMultiSelectProps {
  /** Prefix label rendered before the trigger, e.g. "Columns:". Omit when the field already has an external label (e.g. via a wrapping <FieldWrapper>). */
  label?: string;
  /** Places the visible label before the trigger by default, or above it for stacked forms. */
  labelPosition?: 'inline' | 'above';
  /** Accessible label for the trigger button when the visible label is rendered externally. */
  ariaLabel?: string;
  triggerText: string;
  options: OptionMultiSelectOption[];
  selectedOptionIds: Set<string> | null;
  onToggleOption: (optionId: string) => void;
  onSelectAllOptions: () => void;
  onSelectNoOptions: () => void;
  onReorderOptions?: (orderedOptionIds: string[]) => void;
  searchPlaceholder?: string;
  emptyMessage?: string;
  noneSelectedText?: string;
  maxVisibleBadges?: number;
  showSelectedBadges?: boolean;
  selectedBadgesLayout?: 'inline' | 'wrap' | 'list';
  className?: string;
  triggerClassName?: string;
  badgesClassName?: string;
  /** className applied to each option's label and its selected badge. */
  optionClassName?: string;
}

function optionLabel(option: OptionMultiSelectOption): string {
  return option.label ?? option.value;
}

function optionTitle(option: OptionMultiSelectOption): string {
  return option.title ?? optionLabel(option);
}

export function OptionMultiSelect({
  label,
  labelPosition = 'inline',
  ariaLabel,
  triggerText,
  options,
  selectedOptionIds,
  onToggleOption,
  onSelectAllOptions,
  onSelectNoOptions,
  onReorderOptions,
  searchPlaceholder = 'Search options…',
  emptyMessage = 'No options found',
  noneSelectedText = 'None selected',
  maxVisibleBadges = 6,
  showSelectedBadges = true,
  selectedBadgesLayout = 'inline',
  className,
  triggerClassName,
  badgesClassName,
  optionClassName,
}: OptionMultiSelectProps) {
  const [search, setSearch] = useState('');

  const isSelected = (value: string): boolean =>
    selectedOptionIds ? selectedOptionIds.has(value) : true;

  const selectedOptions = useMemo(() => {
    if (!selectedOptionIds) {
      return options;
    }
    const optionsById = new Map(options.map(option => [option.value, option]));
    return [...selectedOptionIds]
      .map(optionId => optionsById.get(optionId))
      .filter((option): option is OptionMultiSelectOption => option !== undefined);
  }, [options, selectedOptionIds]);

  const commitDrop = useCallback(
    (draggedId: string, targetId: string, position: DragReorderPosition) => {
      if (!onReorderOptions || draggedId === targetId) {
        return;
      }
      const ordered = selectedOptions.map(option => option.value);
      const withoutDragged = ordered.filter(optionId => optionId !== draggedId);
      const targetIndex = withoutDragged.indexOf(targetId);
      if (targetIndex < 0) {
        return;
      }
      withoutDragged.splice(targetIndex + (position === 'after' ? 1 : 0), 0, draggedId);
      onReorderOptions(withoutDragged);
    },
    [onReorderOptions, selectedOptions]
  );
  const dragDrop = useDragReorder(commitDrop);

  const filteredOptions = useMemo(() => {
    if (!search) {
      return options;
    }
    const needle = search.toLowerCase();
    return options.filter(option =>
      `${optionLabel(option)} ${option.description ?? ''}`.toLowerCase().includes(needle)
    );
  }, [options, search]);

  const triggerLabel =
    selectedOptions.length === 0
      ? triggerText
      : selectedOptions.length === 1
        ? optionLabel(selectedOptions[0])
        : `${selectedOptions.length} selected`;

  return (
    <div
      className={cn(
        'flex gap-1',
        labelPosition === 'above' ? 'flex-col items-stretch' : 'items-center',
        label ? 'px-3 py-1.5 border-t border-border/50' : 'min-w-0',
        selectedBadgesLayout !== 'inline' && 'flex-wrap',
        className
      )}
    >
      {label && (
        <label
          className={cn(
            'shrink-0 text-xs text-muted-foreground',
            labelPosition === 'inline' && 'mr-1'
          )}
        >
          {label}
          {labelPosition === 'inline' && ':'}
        </label>
      )}
      <Popover
        onOpenChange={open => {
          if (!open) {
            setSearch('');
          }
        }}
      >
        <PopoverTrigger asChild>
          <Button
            variant="outline"
            size="sm"
            role="combobox"
            aria-label={ariaLabel ?? label}
            className={cn(
              'h-7 min-w-36 cursor-pointer justify-between gap-2 px-2 text-xs font-normal hover:bg-background hover:text-foreground',
              triggerClassName,
              labelPosition === 'above' && 'w-full flex-none'
            )}
          >
            <span
              className="flex-1 truncate text-left"
              title={selectedOptions.length === 1 ? optionTitle(selectedOptions[0]) : undefined}
            >
              {triggerLabel}
            </span>
            {selectedOptions.length > 0 && (
              <span
                role="button"
                aria-label={`Clear ${ariaLabel ?? label ?? triggerText}`}
                className="shrink-0 cursor-pointer text-muted-foreground transition-colors hover:text-foreground"
                onPointerDown={e => {
                  e.stopPropagation();
                  e.preventDefault();
                }}
                onClick={e => {
                  e.stopPropagation();
                  onSelectNoOptions();
                }}
              >
                <X className="size-3!" />
              </span>
            )}
            <ChevronDown className="text-muted-foreground shrink-0 opacity-70" />
          </Button>
        </PopoverTrigger>
        <PopoverContent className="w-64 p-2" align="start" side="bottom">
          <div className="relative mb-2">
            <Search className="absolute left-2 top-1/2 -translate-y-1/2 size-3 text-muted-foreground pointer-events-none" />
            <Input
              type="search"
              className="h-7 pl-7 pr-2 text-xs md:text-xs"
              placeholder={searchPlaceholder}
              aria-label={searchPlaceholder}
              value={search}
              onChange={e => setSearch(e.target.value)}
              autoFocus
            />
          </div>
          <div className="flex gap-1 mb-2 border-b border-border pb-2">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={onSelectAllOptions}
              className="h-6 px-2 text-xs text-foreground hover:text-foreground"
            >
              All
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={onSelectNoOptions}
              className="h-6 px-2 text-xs text-foreground hover:text-foreground"
            >
              None
            </Button>
          </div>
          <div role="listbox" aria-multiselectable className="max-h-52 overflow-y-auto space-y-0.5">
            {filteredOptions.map(option => {
              const checked = isSelected(option.value);
              return (
                <button
                  key={option.value}
                  type="button"
                  role="option"
                  aria-selected={checked}
                  data-state={checked ? 'checked' : 'unchecked'}
                  onClick={() => onToggleOption(option.value)}
                  className={cn(
                    'relative flex w-full cursor-pointer select-none items-center gap-2 rounded-sm px-2 py-1 text-xs outline-none',
                    'transition-colors hover:bg-accent hover:text-accent-foreground',
                    'focus-visible:bg-accent focus-visible:text-accent-foreground'
                  )}
                >
                  <span
                    aria-hidden
                    className={cn(
                      'mt-0.5 flex size-3.5 shrink-0 items-center justify-center rounded-sm border transition-colors',
                      checked
                        ? 'bg-primary border-primary text-primary-foreground'
                        : 'border-input bg-background'
                    )}
                  >
                    {checked && <Check className="size-2.5" strokeWidth={3} />}
                  </span>
                  <span className="min-w-0 flex-1 text-left">
                    <span
                      className={cn('block truncate', optionClassName)}
                      title={optionTitle(option)}
                    >
                      {optionLabel(option)}
                    </span>
                    {option.description && (
                      <span className="block truncate text-[10px] text-muted-foreground">
                        {option.description}
                      </span>
                    )}
                  </span>
                </button>
              );
            })}
            {filteredOptions.length === 0 && (
              <p className="text-xs text-muted-foreground text-center py-2">{emptyMessage}</p>
            )}
          </div>
        </PopoverContent>
      </Popover>
      {showSelectedBadges && (
        <div
          className={cn(
            'flex-1 min-w-0',
            selectedBadgesLayout !== 'inline' && 'w-full flex-none',
            badgesClassName
          )}
        >
          {selectedOptions.length === 0 ? (
            <span className="text-xs text-muted-foreground italic">{noneSelectedText}</span>
          ) : selectedBadgesLayout === 'list' ? (
            <SelectedItemList
              items={selectedOptions}
              getItemId={option => option.value}
              getItemLabel={optionLabel}
              getItemTitle={optionTitle}
              onRemoveItem={onToggleOption}
              onReorderItems={onReorderOptions}
              itemClassName={optionClassName}
            />
          ) : (
            <TruncatedBadgeList
              items={selectedOptions}
              maxVisible={
                onReorderOptions || selectedBadgesLayout === 'wrap'
                  ? selectedOptions.length
                  : maxVisibleBadges
              }
              getItemKey={option => option.value}
              getItemLabel={optionLabel}
              overflowBadgeClassName="px-1.5 py-0"
              renderBadge={option => {
                const dropPosition = dragDrop.getDropTargetPosition(option.value);
                return (
                  <Badge
                    variant="outline"
                    draggable={onReorderOptions !== undefined}
                    onDragStart={event => dragDrop.handleDragStart(event, option.value)}
                    onDragOver={event => dragDrop.handleDragOver(event, option.value)}
                    onDragLeave={event => dragDrop.handleDragLeave(event, option.value)}
                    onDrop={event => dragDrop.handleDrop(event, option.value)}
                    onDragEnd={dragDrop.handleDragEnd}
                    className={cn(
                      'px-1.5 py-0 text-data bg-foreground/10 border-foreground/40 hover:bg-primary/15',
                      onReorderOptions && 'cursor-grab select-none active:cursor-grabbing',
                      dragDrop.draggedId === option.value && 'opacity-45',
                      optionClassName
                    )}
                    style={
                      dropPosition
                        ? {
                            boxShadow:
                              dropPosition === 'before'
                                ? 'inset 3px 0 0 hsl(var(--primary))'
                                : 'inset -3px 0 0 hsl(var(--primary))',
                          }
                        : undefined
                    }
                  >
                    <span className="truncate" title={optionTitle(option)}>
                      {optionLabel(option)}
                    </span>
                    <button
                      type="button"
                      draggable={false}
                      onClick={e => {
                        e.stopPropagation();
                        onToggleOption(option.value);
                      }}
                      aria-label={`Remove ${optionLabel(option)}`}
                      className="ml-0.5 rounded-sm opacity-70 hover:opacity-100 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring cursor-pointer"
                    >
                      <X className="size-2.5" />
                    </button>
                  </Badge>
                );
              }}
            />
          )}
        </div>
      )}
    </div>
  );
}
