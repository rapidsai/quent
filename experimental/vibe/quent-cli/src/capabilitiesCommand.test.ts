// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { afterEach, describe, expect, it, vi } from 'vitest';
import { capabilitiesCommand } from './capabilitiesCommand';

describe('capabilities command', () => {
  afterEach(() => vi.restoreAllMocks());

  it('describes every registered command and machine contract', async () => {
    const write = vi.spyOn(process.stdout, 'write').mockReturnValue(true);

    await capabilitiesCommand.run(['--json']);

    const output = JSON.parse(String(write.mock.calls[0]![0]));
    expect(output).toMatchObject({
      schemaVersion: 3,
      command: 'capabilities',
      data: {
        schemaVersion: 2,
        machineOutputSchemaVersion: 3,
        exitCodes: { missing_selection: 3, connectivity: 5 },
      },
    });
    expect(output.data.commands.map((command: { id: string }) => command.id)).toContain('session');
    expect(
      output.data.commands.find((command: { id: string }) => command.id === 'query-diff')
    ).toMatchObject({
      outputSchema: 'schemas/query-diff-output.schema.json',
      options: expect.arrayContaining([
        expect.objectContaining({ name: 'metric', whenOmitted: 'required-in-non-interactive' }),
        expect.objectContaining({ name: 'candidate-query', whenOmitted: 'may-prompt' }),
        expect.objectContaining({ name: 'baseline-source', whenOmitted: 'may-prompt' }),
      ]),
    });
  });
});
