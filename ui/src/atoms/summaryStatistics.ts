// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { atom } from 'jotai';
import type { SummaryStatisticCard } from '@/features/view-state/viewState.schema';

export const summaryStatisticCardsAtom = atom<SummaryStatisticCard[]>([]);
