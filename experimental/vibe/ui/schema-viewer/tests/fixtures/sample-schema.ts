// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { openSchema } from '@quent/schema';
import document from './sample-schema.json';

export const sampleSchema = await openSchema(document);
