// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { HttpApiError } from '@quent/client';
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

  it.each([
    [400, 'usage', 2],
    [401, 'trust_auth', 4],
    [403, 'trust_auth', 4],
    [408, 'connectivity', 5],
    [429, 'connectivity', 5],
    [500, 'connectivity', 5],
    [503, 'connectivity', 5],
    [404, 'internal', 1],
  ])('classifies HTTP %i by status with or without a typed error', (status, code, exitCode) => {
    const structured = new HttpApiError(status, 'misleading reason: unauthorized network');
    const legacy = new Error(`API Error: ${status}`);
    expect(classifyCliError(structured)).toMatchObject({ code, exitCode });
    expect(classifyCliError(legacy)).toMatchObject({ code, exitCode });
  });

  it.each([
    'Query "connection timed out" was not found.',
    'Source "distrust" references a missing engine.',
    'Query "API Error: 401" was not found.',
    "Unexpected token '<', is not valid JSON",
    'API Error: 404 Unauthorized',
    'API Error: 5030',
    'fetch failed',
  ])('does not infer a classification from arbitrary text: %s', message => {
    expect(classifyCliError(new Error(message))).toEqual({
      code: 'internal',
      message,
      exitCode: 1,
    });
  });

  it('recognizes transport codes inside Node fetch causes', () => {
    const refused = Object.assign(new Error('connect'), { code: 'ECONNREFUSED' });
    const error = new TypeError('fetch failed', { cause: new AggregateError([refused]) });
    expect(classifyCliError(error)).toMatchObject({ code: 'connectivity', exitCode: 5 });
    expect(classifyCliError(new DOMException('any message', 'TimeoutError'))).toMatchObject({
      code: 'connectivity',
      exitCode: 5,
    });
    expect(classifyCliError(new DOMException('connection closed', 'AbortError'))).toMatchObject({
      code: 'internal',
      exitCode: 1,
    });
  });
});
