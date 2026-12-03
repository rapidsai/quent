// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { ALL_FSMS, ResourceGroup, type FsmTypeSelection } from '@quent/utils';
import { InlineSelector } from './InlineSelector';
import { DataText } from '../ui/data-text';

const FSM_ALL = '__all_fsms__';

interface ResourceGroupRowProps {
  group: ResourceGroup;
  id: string;
  availableResourceTypes?: string[];
  selectedType?: string;
  onTypeChange?: (itemId: string, type: string) => void;
  availableFsmTypes?: FsmTypeSelection[];
  selectedFsmType?: string | null;
  onFsmChange?: (itemId: string, fsmType: string | null) => void;
  verbose?: boolean;
}

/** Group row showing resource group name and optional resource-type/FSM inline selectors. */
export const ResourceGroupRow = ({
  group,
  id,
  availableResourceTypes,
  selectedType,
  onTypeChange,
  availableFsmTypes,
  selectedFsmType,
  onFsmChange,
}: ResourceGroupRowProps): React.ReactNode => {
  const hasMultipleChildTypes = (availableResourceTypes?.length ?? 0) > 1;
  const fsmCount = availableFsmTypes?.length ?? 0;
  const hasOneFsm = fsmCount === 1;
  const hasMultipleFsms = fsmCount > 1;
  const fsmOptions = (availableFsmTypes ?? []).map(type => ({
    value: type === ALL_FSMS ? FSM_ALL : type.Type,
    label: type === ALL_FSMS ? 'All' : type.Type,
  }));

  const showType = hasMultipleChildTypes && selectedType && onTypeChange && availableResourceTypes;
  const showFsmStatic = hasOneFsm;
  const showFsmSelector = hasMultipleFsms && onFsmChange && fsmOptions.length > 0;
  const hasMetadata = showType || showFsmStatic || showFsmSelector;

  return (
    <div className="min-w-0 pb-1">
      <DataText className="block truncate text-xs font-bold leading-none">
        {group.instance_name}
      </DataText>
      {hasMetadata && (
        <div className="flex min-w-0 flex-col gap-y-1">
          {showType && (
            <InlineSelector
              id={`${id}-resource-type`}
              label="Type"
              value={selectedType!}
              options={availableResourceTypes!}
              onChange={(_, value) => onTypeChange!(id, value)}
            />
          )}
          {showFsmStatic && (
            <span className="block truncate text-[11px] leading-none text-muted-foreground">
              FSM: <DataText className="text-foreground">{fsmOptions[0]!.label}</DataText>
            </span>
          )}
          {showFsmSelector && (
            <InlineSelector
              id={`${id}-fsm`}
              label="FSM"
              value={selectedFsmType ?? FSM_ALL}
              options={fsmOptions}
              onChange={(_, value) => onFsmChange!(id, value === FSM_ALL ? null : value)}
            />
          )}
        </div>
      )}
    </div>
  );
};
