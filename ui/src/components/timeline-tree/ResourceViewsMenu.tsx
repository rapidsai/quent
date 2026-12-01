// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { MouseEvent } from 'react';
import { ChevronDown, Layers3 } from 'lucide-react';
import {
  Button,
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from '@quent/components';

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
  if (options.length === 0) {
    return null;
  }

  const activeCount = options.filter(option => option.isActive).length;
  const stopRowClick = (event: MouseEvent) => event.stopPropagation();

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          type="button"
          variant="outline"
          size="xs"
          aria-label={`Timeline views, ${activeCount} shown`}
          className="h-6 shrink-0 gap-1 px-1.5 text-[11px] text-muted-foreground"
          onClick={stopRowClick}
        >
          <Layers3 />
          Views · {activeCount}
          <ChevronDown />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-44" onClick={stopRowClick}>
        <DropdownMenuLabel className="text-xs">Timeline views</DropdownMenuLabel>
        {options.map(option => (
          <DropdownMenuCheckboxItem
            key={option.id}
            checked={option.isActive}
            onCheckedChange={checked => onActiveChange(option.id, checked === true)}
            onSelect={event => event.preventDefault()}
          >
            {option.label}
          </DropdownMenuCheckboxItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
