// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { describe, expect, it } from 'vitest';
import { classifyCliError, CliError, cliExitCodes } from './cliErrors';

describe('CLI errors', () => {
  it('preserves typed error codes and exits', () => {
    expect(classifyCliError(new CliError('Choose a query.', 'missing_selection'))).toEqual({
      code: 'missing_selection',
      message: 'Choose a query.',
      exitCode: cliExitCodes.missing_selection,
    });
  });

  it('classifies connectivity and trust failures', () => {
    expect(classifyCliError(new Error('API Error: 503'))).toMatchObject({
      code: 'connectivity',
      exitCode: 5,
    });
    expect(classifyCliError(new Error('remote trust denied'))).toMatchObject({
      code: 'trust_auth',
      exitCode: 4,
    });
  });
});
