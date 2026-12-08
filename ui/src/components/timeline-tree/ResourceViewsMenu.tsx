// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useMemo, useRef, useState, type MouseEvent } from 'react';
import { atom, useAtomValue } from 'jotai';
import { ChevronDown, Layers3 } from 'lucide-react';
import {
  Button,
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from '@quent/components';
import { cn } from '@quent/utils';
import { expandedIdsAtom } from '@/atoms/resourceTree';

export interface ResourceViewOption {
  id: string;
  label: string;
}

interface ResourceViewsMenuProps {
  options: readonly ResourceViewOption[];
  onActiveChange: (id: string, isActive: boolean) => void;
}

function ResourceViewMenuItem({
  option,
  onActiveChange,
  onPointerSelect,
  onSelect,
}: {
  option: ResourceViewOption;
  onActiveChange: (id: string, isActive: boolean) => void;
  onPointerSelect: () => void;
  onSelect: () => void;
}) {
  const isActiveAtom = useMemo(() => atom(get => get(expandedIdsAtom).has(option.id)), [option.id]);
  const isActive = useAtomValue(isActiveAtom);

  return (
    <DropdownMenuCheckboxItem
      checked={isActive}
      onPointerDown={onPointerSelect}
      onSelect={onSelect}
      onCheckedChange={checked => {
        onActiveChange(option.id, checked === true);
      }}
    >
      {option.label}
    </DropdownMenuCheckboxItem>
  );
}

export function ResourceViewsMenu({ options, onActiveChange }: ResourceViewsMenuProps) {
  const [isOpen, setIsOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const hideTriggerAfterCloseRef = useRef(false);
  const pointerSelectedRef = useRef(false);

  if (options.length === 0) {
    return null;
  }

  const stopRowClick = (event: MouseEvent) => event.stopPropagation();

  return (
    <span
      className={cn(
        'inline-flex w-0 shrink-0 overflow-hidden opacity-0 group-hover/info:ml-1 group-hover/info:w-auto group-hover/info:overflow-visible group-hover/info:opacity-100 focus-within:ml-1 focus-within:w-auto focus-within:overflow-visible focus-within:opacity-100',
        isOpen && 'ml-1 w-auto overflow-visible opacity-100'
      )}
    >
      <DropdownMenu
        open={isOpen}
        onOpenChange={open => {
          if (open) {
            hideTriggerAfterCloseRef.current = false;
            pointerSelectedRef.current = false;
          }
          setIsOpen(open);
        }}
      >
        <DropdownMenuTrigger asChild>
          <Button
            ref={triggerRef}
            type="button"
            variant="outline"
            size="xs"
            aria-label="Timeline views"
            title="Timeline views"
            data-timeline-views={options.map(option => option.label).join(' ')}
            className="h-5 shrink-0 gap-0.5 px-[3px] text-[11px] text-muted-foreground [&_svg]:size-3.5"
            onClick={stopRowClick}
          >
            <Layers3 />
            <ChevronDown />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="end"
          className="min-w-44"
          onClick={stopRowClick}
          onKeyDown={() => {
            pointerSelectedRef.current = false;
          }}
          onEscapeKeyDown={() => {
            hideTriggerAfterCloseRef.current = false;
          }}
          onCloseAutoFocus={event => {
            // Only blur after pointer dismissal so keyboard users keep focus on the trigger.
            if (hideTriggerAfterCloseRef.current) {
              hideTriggerAfterCloseRef.current = false;
              event.preventDefault();
              triggerRef.current?.blur();
            }
          }}
          onPointerDownOutside={() => {
            hideTriggerAfterCloseRef.current = true;
          }}
        >
          <DropdownMenuLabel className="text-xs">Timeline views</DropdownMenuLabel>
          {options.map(option => (
            <ResourceViewMenuItem
              key={option.id}
              option={option}
              onActiveChange={onActiveChange}
              onPointerSelect={() => {
                pointerSelectedRef.current = true;
              }}
              onSelect={() => {
                hideTriggerAfterCloseRef.current = pointerSelectedRef.current;
                pointerSelectedRef.current = false;
              }}
            />
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
    </span>
  );
}
