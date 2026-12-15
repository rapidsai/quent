// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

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

function isParseArgsError(error: unknown): boolean {
  return (
    error instanceof Error &&
    'code' in error &&
    typeof error.code === 'string' &&
    error.code.startsWith('ERR_PARSE_ARGS_')
  );
}

export function classifyCliError(error: unknown): CliFailure {
  if (error instanceof CliError) {
    return {
      code: error.code,
      message: error.message,
      exitCode: cliExitCodes[error.code],
    };
  }
  const message = errorMessage(error);
  if (isParseArgsError(error)) {
    return { code: 'usage', message, exitCode: cliExitCodes.usage };
  }
  if (
    /trust|unauthori[sz]ed|forbidden|bearer token|auth(?:entication)? token|QUENT_OPEN_TOKEN|credentials?/iu.test(
      message
    )
  ) {
    return { code: 'trust_auth', message, exitCode: cliExitCodes.trust_auth };
  }
  if (
    /API Error:\s*(?:408|429|5\d\d)|ECONN|fetch failed|network|timed? out|connection/iu.test(
      message
    )
  ) {
    return { code: 'connectivity', message, exitCode: cliExitCodes.connectivity };
  }
  return { code: 'internal', message, exitCode: cliExitCodes.internal };
}

export function missingSelection(message: string): CliError {
  return new CliError(message, 'missing_selection');
}
