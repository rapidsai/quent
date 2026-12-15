// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { RuleOperator } from '@quent/hooks';
import type { StatisticField } from '@quent/utils';
import { Search } from 'lucide-react';
import { Badge } from '../../ui/badge';
import { Popover, PopoverContent, PopoverTrigger } from '../../ui/popover';
import { DAGSelectionControls } from './DAGSelectionControls';

interface DAGSelectionPopoverProps {
  operators: readonly RuleOperator[];
  operatorStatFields: StatisticField[];
  selectedNodeCount: number;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function DAGSelectionPopover({
  operators,
  operatorStatFields,
  selectedNodeCount,
  open,
  onOpenChange,
}: DAGSelectionPopoverProps) {
  return (
    <Popover open={open} onOpenChange={onOpenChange}>
      <PopoverTrigger asChild>
        <button
          type="button"
          aria-label="Select nodes"
          className="relative inline-flex aspect-square min-h-9 self-stretch shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted-foreground transition-colors hover:bg-accent hover:text-accent-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring focus-visible:ring-offset-2"
          title="Select nodes"
        >
          <Search className="size-4" />
          {selectedNodeCount > 0 && (
            <Badge
              data-testid="selection-count"
              className="absolute -right-1 -top-1 h-4 min-w-4 px-1 text-[10px] leading-none"
            >
              {selectedNodeCount}
            </Badge>
          )}
        </button>
      </PopoverTrigger>
      <PopoverContent
        className="max-h-[min(70vh,36rem)] w-[min(36rem,calc(100vw-2rem))] overflow-y-auto p-0"
        onPointerDownOutside={() => onOpenChange(false)}
      >
        <div className="bg-card p-2">
          <DAGSelectionControls
            operators={operators}
            operatorStatFields={operatorStatFields}
            selectedNodeCount={selectedNodeCount}
          />
        </div>
      </PopoverContent>
    </Popover>
  );
}
