// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { HttpApiError } from '@quent/client';

export const cliExitCodes = {
  success: 0,
  internal: 1,
  usage: 2,
  missing_selection: 3,
  trust_auth: 4,
  connectivity: 5,
} as const;

export type CliErrorCode = Exclude<keyof typeof cliExitCodes, 'success'>;

export class CliError extends Error {
  constructor(
    message: string,
    readonly code: CliErrorCode
  ) {
    super(message);
    this.name = 'CliError';
  }
}

export interface CliFailure {
  code: CliErrorCode;
  message: string;
  exitCode: number;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function classifyHttpStatus(status: number): CliErrorCode {
  if (status === 400) {
    return 'usage';
  }
  if (status === 401 || status === 403) {
    return 'trust_auth';
  }
  if (status === 408 || status === 429 || (status >= 500 && status < 600)) {
    return 'connectivity';
  }
  return 'internal';
}

const transportCodes = new Set([
  'ECONNABORTED',
  'ECONNREFUSED',
  'ECONNRESET',
  'EHOSTUNREACH',
  'ENETUNREACH',
  'ENOTFOUND',
  'EAI_AGAIN',
  'EPIPE',
  'ETIMEDOUT',
  'UND_ERR_CONNECT_TIMEOUT',
  'UND_ERR_HEADERS_TIMEOUT',
  'UND_ERR_BODY_TIMEOUT',
  'UND_ERR_SOCKET',
]);

function errorCode(error: unknown): string | undefined {
  if (error && typeof error === 'object' && 'code' in error && typeof error.code === 'string') {
    return error.code;
  }
  return undefined;
}

function hasTransportCode(error: unknown, seen = new Set<unknown>()): boolean {
  if (!error || typeof error !== 'object' || seen.has(error)) {
    return false;
  }
  seen.add(error);
  const code = errorCode(error);
  return (
    (code !== undefined && transportCodes.has(code)) ||
    (error instanceof DOMException && error.name === 'TimeoutError') ||
    (error instanceof AggregateError &&
      error.errors.some(cause => hasTransportCode(cause, seen))) ||
    ('cause' in error && hasTransportCode(error.cause, seen))
  );
}

function classifyCode(error: unknown): CliErrorCode {
  if (error instanceof CliError) {
    return error.code;
  }
  if (errorCode(error)?.startsWith('ERR_PARSE_ARGS_')) {
    return 'usage';
  }
  if (error instanceof HttpApiError) {
    return classifyHttpStatus(error.status);
  }
  if (error instanceof AggregateError) {
    const codes = error.errors.map(classifyCode);
    return codes.includes('trust_auth')
      ? 'trust_auth'
      : (codes.find(code => code !== 'internal') ?? 'internal');
  }
  if (hasTransportCode(error)) {
    return 'connectivity';
  }
  // Legacy HTTP errors without a structured status. Never inspect the reason phrase.
  const status = /^API Error: (\d{3})(?=\s|$)/u.exec(errorMessage(error))?.[1];
  return status ? classifyHttpStatus(Number(status)) : 'internal';
}

export function classifyCliError(error: unknown): CliFailure {
  const code = classifyCode(error);
  return { code, message: errorMessage(error), exitCode: cliExitCodes[code] };
}

export function missingSelection(message: string): CliError {
  return new CliError(message, 'missing_selection');
}
