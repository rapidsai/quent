// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { afterEach, describe, expect, it } from 'vitest';
import { isNonInteractive, parseGlobalArgs, setNonInteractive } from './cliContext';

describe('global CLI context', () => {
  afterEach(() => setNonInteractive(false));

  it('accepts non-interactive before or after the command', () => {
    expect(parseGlobalArgs(['--non-interactive', 'engines', '--json'])).toEqual({
      args: ['engines', '--json'],
      nonInteractive: true,
    });
    expect(parseGlobalArgs(['engines', '--json', '--non-interactive'])).toEqual({
      args: ['engines', '--json'],
      nonInteractive: true,
    });
  });

  it('stores the prompt policy', () => {
    setNonInteractive(true);
    expect(isNonInteractive()).toBe(true);
  });
});
