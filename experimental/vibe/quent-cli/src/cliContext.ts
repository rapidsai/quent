// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

let nonInteractive = false;

export function setNonInteractive(value: boolean): void {
  nonInteractive = value;
}

export function isNonInteractive(): boolean {
  return nonInteractive;
}

export interface ParsedGlobalArgs {
  args: string[];
  nonInteractive: boolean;
}

export function parseGlobalArgs(args: readonly string[]): ParsedGlobalArgs {
  return {
    args: args.filter(arg => arg !== '--non-interactive'),
    nonInteractive: args.includes('--non-interactive'),
  };
}
