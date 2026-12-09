// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { Resource } from '@quent/utils';
import { DataText } from '../ui/data-text';

interface ResourceRowProps {
  resource: Resource;
}

/** Leaf row displaying a single resource's instance name and type. */
export const ResourceRow = ({ resource }: ResourceRowProps): React.ReactNode => {
  return (
    <div className="my-0.5 min-w-0">
      <span className="block truncate text-xs font-bold leading-none">
        {resource.instance_name}
      </span>
      {resource.type_name !== resource.instance_name && resource.type_name && (
        <p className="mt-0.5 truncate text-[11px] font-normal leading-none text-muted-foreground">
          Type: <DataText className="text-foreground">{resource.type_name}</DataText>
        </p>
      )}
    </div>
  );
};
