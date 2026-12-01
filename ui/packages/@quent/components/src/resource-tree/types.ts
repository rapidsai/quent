// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { EntityTypeValue } from '@quent/utils';
import { LucideIcon } from 'lucide-react';

export type TreeTableItem<TEntity = EntityTypeValue> = {
  id: string;
  type: string;
  entity: TEntity;
  icon?: LucideIcon;
  children?: TreeTableItem<TEntity>[];
  availableResourceTypes?: string[];
  /** The row is not drawn on its own; its parent's row draws its content while the parent is open. */
  rendersInParent?: boolean;
  /** The row remains visible directly beneath its parent without making the parent expandable. */
  attachedToParent?: boolean;
};
