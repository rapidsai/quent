// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

export interface CliOptionDescriptor {
  name: string;
  description: string;
  type: 'boolean' | 'string';
  valueName?: string;
  multiple?: boolean;
  negatable?: boolean;
  requiredInNonInteractive?: boolean;
  sensitive?: boolean;
}

export const nonInteractiveOption: CliOptionDescriptor = {
  name: 'non-interactive',
  type: 'boolean',
  description: 'Disable every prompt and fail when a required selection is omitted.',
};

export interface AskCommand {
  id: string;
  explanation: string;
  usage: string;
  options?: readonly CliOptionDescriptor[];
  outputSchema: string;
  promptsWhenOmitted?: readonly string[];
  availableInLoop?: boolean;
  run(args: string[]): Promise<void>;
}

export interface CommandCapability {
  id: string;
  explanation: string;
  usage: string;
  options: readonly CliOptionDescriptor[];
  outputSchema: string;
  promptsWhenOmitted: readonly string[];
}

export function commandCapability(command: AskCommand): CommandCapability {
  return {
    id: command.id,
    explanation: command.explanation,
    usage: command.usage,
    options: command.options ?? [],
    outputSchema: command.outputSchema,
    promptsWhenOmitted: command.promptsWhenOmitted ?? [],
  };
}

export function renderCommandUsage(
  id: string,
  options: readonly CliOptionDescriptor[],
  synopsis = '[options]',
  footer?: string
): string {
  const allOptions = [...options, nonInteractiveOption];
  const labels = allOptions.map(option => {
    const value = option.type === 'string' ? ` ${option.valueName ?? 'VALUE'}` : '';
    const prefix = option.negatable ? '--[no-]' : '--';
    return `  ${prefix}${option.name}${value}`;
  });
  const width = Math.max(0, ...labels.map(label => label.length)) + 2;
  const rendered = labels
    .map((label, index) => {
      const option = allOptions[index]!;
      const required = option.requiredInNonInteractive ? ' (required with --non-interactive)' : '';
      return `${label.padEnd(width)}${option.description}${required}`;
    })
    .join('\n');
  return `Usage:
  pixi run quent ${id} ${synopsis}

Options:
${rendered}${footer ? `\n\n${footer}` : ''}`;
}
