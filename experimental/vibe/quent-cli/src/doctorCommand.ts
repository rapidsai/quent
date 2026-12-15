// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { access } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { renderCommandUsage, type AskCommand, type CliOptionDescriptor } from './askCommand.types';
import { cliExitCodes } from './cliErrors';
import { machineResult, serializeMachineOutput } from './machineOutput';

type DoctorStatus = 'fail' | 'ok' | 'skip' | 'warn';

export interface DoctorCheck {
  id: string;
  status: DoctorStatus;
  message: string;
}

export interface DoctorRuntime {
  fetch(input: string, init?: RequestInit): Promise<Response>;
  nodeVersion: string;
  environment: NodeJS.ProcessEnv;
  canAccess(path: string): Promise<boolean>;
}

const packageRoot = fileURLToPath(new URL('..', import.meta.url));
const repositoryRoot = fileURLToPath(new URL('../../../..', import.meta.url));

const defaultRuntime: DoctorRuntime = {
  fetch,
  nodeVersion: process.versions.node,
  environment: process.env,
  async canAccess(path) {
    try {
      await access(path);
      return true;
    } catch {
      return false;
    }
  },
};

function supportsNode(version: string): boolean {
  const [major = 0, minor = 0] = version.split('.').map(Number);
  return major > 24 || (major === 24 && minor >= 11);
}

function configured(value: string | undefined): boolean {
  return Boolean(value?.trim());
}

export async function runDoctor(
  args: string[],
  runtime: DoctorRuntime = defaultRuntime
): Promise<DoctorCheck[]> {
  const { values } = parseArgs({
    args,
    allowPositionals: false,
    options: {
      'api-base': { type: 'string' },
      'db-api-base-url': { type: 'string' },
      'db-run': { type: 'string', multiple: true },
      'db-token': { type: 'string' },
      json: { type: 'boolean' },
    },
  });
  const checks: DoctorCheck[] = [];
  checks.push({
    id: 'node',
    status: supportsNode(runtime.nodeVersion) ? 'ok' : 'fail',
    message: `Node ${runtime.nodeVersion}; requires >=24.11.0.`,
  });

  const workspaceFiles = ['pixi.toml', 'Cargo.toml', 'crates/open/Cargo.toml'];
  const workspaceReady = (
    await Promise.all(workspaceFiles.map(path => runtime.canAccess(`${repositoryRoot}/${path}`)))
  ).every(Boolean);
  checks.push({
    id: 'workspace',
    status: workspaceReady ? 'ok' : 'fail',
    message: workspaceReady
      ? 'Repository and quent-open workspace files are available.'
      : 'Run from a complete Quent checkout with quent-open.',
  });

  const dependenciesReady = await runtime.canAccess(`${packageRoot}/node_modules/.bin/tsx`);
  checks.push({
    id: 'dependencies',
    status: dependenciesReady ? 'ok' : 'fail',
    message: dependenciesReady
      ? 'CLI dependencies are installed.'
      : 'Run the CLI pnpm install command.',
  });

  const localApi = values['api-base'] ?? runtime.environment.QUENT_API_BASE_URL;
  if (configured(localApi)) {
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 5_000);
    try {
      const response = await runtime.fetch(
        `${localApi!.replace(/\/+$/u, '')}/engines?with_metadata=true`,
        { signal: controller.signal }
      );
      checks.push({
        id: 'local-api',
        status: response.ok ? 'ok' : 'fail',
        message: response.ok
          ? `Local API is reachable at ${localApi}.`
          : `Local API returned HTTP ${response.status}.`,
      });
    } catch (error) {
      checks.push({
        id: 'local-api',
        status: 'fail',
        message: `Local API is unreachable: ${error instanceof Error ? error.message : String(error)}`,
      });
    } finally {
      clearTimeout(timeout);
    }
  } else {
    checks.push({
      id: 'local-api',
      status: 'skip',
      message: 'Set --api-base or QUENT_API_BASE_URL to check local connectivity.',
    });
  }

  const dbRuns = values['db-run'] ?? [];
  if (dbRuns.length > 0) {
    const apiConfigured = configured(
      values['db-api-base-url'] ?? runtime.environment.QUENT_OPEN_API_BASE_URL
    );
    const tokenConfigured = configured(values['db-token'] ?? runtime.environment.QUENT_OPEN_TOKEN);
    checks.push({
      id: 'database-api',
      status: apiConfigured ? 'ok' : 'fail',
      message: apiConfigured
        ? 'Benchmarking API is configured.'
        : 'Set --db-api-base-url or QUENT_OPEN_API_BASE_URL.',
    });
    checks.push({
      id: 'database-token',
      status: tokenConfigured ? 'ok' : 'warn',
      message: tokenConfigured
        ? 'Benchmarking token is configured.'
        : 'QUENT_OPEN_TOKEN is not set; public APIs may still work.',
    });
  } else {
    checks.push({
      id: 'database',
      status: 'skip',
      message: 'Pass --db-run to check database configuration.',
    });
  }

  const data = {
    healthy: checks.every(check => check.status !== 'fail'),
    checks,
  };
  if (values.json) {
    process.stdout.write(serializeMachineOutput(machineResult('doctor', data)));
  } else {
    process.stdout.write(
      `${checks.map(check => `${check.status.toUpperCase().padEnd(5)} ${check.id}: ${check.message}`).join('\n')}\n`
    );
  }
  if (!data.healthy) {
    const connectivityFailed = checks.some(
      check => check.id === 'local-api' && check.status === 'fail'
    );
    process.exitCode = connectivityFailed ? cliExitCodes.connectivity : cliExitCodes.internal;
  }
  return checks;
}

const doctorOptions = [
  {
    name: 'api-base',
    type: 'string',
    valueName: 'URL',
    description: 'Local Quent REST API to probe.',
  },
  {
    name: 'db-run',
    type: 'string',
    valueName: 'RUN',
    multiple: true,
    description: 'Database run whose configuration should be checked.',
  },
  {
    name: 'db-api-base-url',
    type: 'string',
    valueName: 'URL',
    description: 'Benchmarking API override.',
  },
  {
    name: 'db-token',
    type: 'string',
    valueName: 'TOKEN',
    sensitive: true,
    description: 'Benchmarking token override.',
  },
  { name: 'json', type: 'boolean', description: 'Emit versioned JSON.' },
] satisfies readonly CliOptionDescriptor[];

export const doctorCommand: AskCommand = {
  id: 'doctor',
  explanation: 'Checks CLI runtime, workspace, credentials, and API connectivity.',
  usage: renderCommandUsage('doctor', doctorOptions),
  options: doctorOptions,
  outputSchema: 'schemas/doctor-output.schema.json',
  availableInLoop: false,
  async run(args) {
    await runDoctor(args);
  },
};
