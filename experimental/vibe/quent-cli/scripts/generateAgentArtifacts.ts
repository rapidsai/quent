// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { readFile, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { format } from 'prettier';
import { askCommandRegistry } from '../src/askCommands';
import { cliExitCodes } from '../src/cliErrors';

const START = '<!-- BEGIN GENERATED: QUENT-CLI-CATALOG -->';
const END = '<!-- END GENERATED: QUENT-CLI-CATALOG -->';
const packageRoot = fileURLToPath(new URL('..', import.meta.url));
const repositoryRoot = fileURLToPath(new URL('../../../..', import.meta.url));

const targets = [
  `${packageRoot}/README.md`,
  `${packageRoot}/AGENTS.md`,
  `${repositoryRoot}/.cursor/skills/quent-query-cli/SKILL.md`,
];

function tableOptions(options: string[]): string {
  const groups: string[] = [];
  for (let index = 0; index < options.length; index += 4) {
    groups.push(options.slice(index, index + 4).join(', '));
  }
  return groups.join('<br>') || '—';
}

function generatedCatalog(): string {
  const commands = [...askCommandRegistry.values()].map(command => ({
    id: command.id,
    explanation: command.explanation,
    outputSchema: command.outputSchema,
    options: (command.options ?? [])
      .filter(option => !option.sensitive)
      .map(option => `\`--${option.name}\``),
  }));
  const summary = commands
    .map(
      command =>
        `| \`${command.id}\` | ${command.explanation} | ${tableOptions(command.options)} | \`${command.outputSchema}\` |`
    )
    .join('\n');
  const exits = Object.entries(cliExitCodes)
    .map(([name, code]) => `\`${code}\` ${name}`)
    .join(', ');
  return `${START}
## Generated CLI catalog

Global automation flag: \`--non-interactive\`. Machine output schema:
\`schemas/machine-output.schema.json\`. Sensitive options are omitted.

| Command | Purpose | Arguments/options | Output schema |
| --- | --- | --- | --- |
${summary}

Exit codes: ${exits}; signals retain \`130\` and \`143\`.
${END}`;
}

function replaceGenerated(content: string): string {
  const start = content.indexOf(START);
  const end = content.indexOf(END);
  if (start < 0 || end < start) {
    throw new Error(`Missing generated catalog markers.`);
  }
  return `${content.slice(0, start)}${generatedCatalog()}${content.slice(end + END.length)}`;
}

export async function generateAgentArtifacts(check: boolean): Promise<void> {
  const stale: string[] = [];
  for (const path of targets) {
    const current = await readFile(path, 'utf8');
    const generated = await format(replaceGenerated(current), {
      parser: 'markdown',
      printWidth: 80,
      proseWrap: 'always',
    });
    if (generated === current) {
      continue;
    }
    if (check) {
      stale.push(path);
    } else {
      await writeFile(path, generated);
    }
  }
  if (stale.length > 0) {
    throw new Error(`Generated agent artifacts are stale:\n${stale.join('\n')}`);
  }
}

await generateAgentArtifacts(process.argv.includes('--check'));
