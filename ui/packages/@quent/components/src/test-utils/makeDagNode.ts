// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { DAGNode } from '@quent/utils';

/** Builds a DAGNode for tests; `metadata` only needs the fields the test reads. */
export function makeDagNode(
  id: string,
  { type = 'operator', metadata }: { type?: string; metadata?: Record<string, unknown> } = {}
): DAGNode {
  return { id, label: id, type, metadata } as unknown as DAGNode;
}
