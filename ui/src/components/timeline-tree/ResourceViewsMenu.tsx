// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { useRef, useState, type MouseEvent } from 'react';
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

export interface ResourceViewOption {
  id: string;
  label: string;
  isActive: boolean;
}

interface ResourceViewsMenuProps {
  options: readonly ResourceViewOption[];
  onActiveChange: (id: string, isActive: boolean) => void;
}

export function ResourceViewsMenu({ options, onActiveChange }: ResourceViewsMenuProps) {
  const [isOpen, setIsOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const hideTriggerAfterCloseRef = useRef(false);

  if (options.length === 0) {
    return null;
  }

  const activeCount = options.filter(option => option.isActive).length;
  const stopRowClick = (event: MouseEvent) => event.stopPropagation();

  return (
    <span
      className={cn(
        'inline-flex w-0 shrink-0 overflow-hidden opacity-0 group-hover/info:mx-1 group-hover/info:w-auto group-hover/info:overflow-visible group-hover/info:opacity-100 focus-within:mx-1 focus-within:w-auto focus-within:overflow-visible focus-within:opacity-100',
        isOpen && 'mx-1 w-auto overflow-visible opacity-100'
      )}
    >
      <DropdownMenu open={isOpen} onOpenChange={setIsOpen}>
        <DropdownMenuTrigger asChild>
          <Button
            ref={triggerRef}
            type="button"
            variant="outline"
            size="xs"
            aria-label={`Timeline views, ${activeCount} shown`}
            title="Timeline views"
            data-timeline-views={options.map(option => option.label).join(',')}
            className="h-6 shrink-0 gap-1 px-1.5 text-[11px] text-muted-foreground"
            onClick={stopRowClick}
          >
            <Layers3 />
            {activeCount}
            <ChevronDown />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="end"
          className="min-w-44"
          onClick={stopRowClick}
          onCloseAutoFocus={event => {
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
            <DropdownMenuCheckboxItem
              key={option.id}
              checked={option.isActive}
              onCheckedChange={checked => {
                hideTriggerAfterCloseRef.current = true;
                onActiveChange(option.id, checked === true);
              }}
            >
              {option.label}
            </DropdownMenuCheckboxItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
    </span>
  );
}
