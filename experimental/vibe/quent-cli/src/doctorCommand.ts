// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import { access } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import semver from 'semver';
import packageJson from '../package.json' with { type: 'json' };
import { renderCommandUsage, type AskCommand, type CliOptionDescriptor } from './askCommand.types';
import { cliExitCodes, type CliErrorCode } from './cliErrors';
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

async function probeApi(
  runtime: DoctorRuntime,
  url: string,
  options?: RequestInit
): Promise<{ status: number; ok: boolean }> {
  const response = await runtime.fetch(url, { ...options, signal: AbortSignal.timeout(5_000) });
  void response.body?.cancel().catch(() => {});
  return { status: response.status, ok: response.ok };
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
  const nodeRange = packageJson.engines.node;
  checks.push({
    id: 'node',
    status: semver.satisfies(runtime.nodeVersion, nodeRange) ? 'ok' : 'fail',
    message: `Node ${runtime.nodeVersion}; requires ${nodeRange}.`,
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

  const localApi = (values['api-base'] ?? runtime.environment.QUENT_API_BASE_URL)?.trim();
  if (localApi) {
    try {
      const response = await probeApi(
        runtime,
        `${localApi.replace(/\/+$/u, '')}/engines?with_metadata=true`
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
    }
  } else {
    checks.push({
      id: 'local-api',
      status: 'skip',
      message: 'Set --api-base or QUENT_API_BASE_URL to check local connectivity.',
    });
  }

  const dbRuns = values['db-run'] ?? [];
  let databaseFailure: Extract<CliErrorCode, 'trust_auth' | 'connectivity'> | undefined;
  if (dbRuns.length > 0) {
    const databaseApi = (
      values['db-api-base-url'] ?? runtime.environment.QUENT_OPEN_API_BASE_URL
    )?.trim();
    const token = (values['db-token'] ?? runtime.environment.QUENT_OPEN_TOKEN)?.trim();
    if (databaseApi && token) {
      const response = await probeApi(
        runtime,
        `${databaseApi.replace(/\/+$/u, '')}/api/benchmark-runs/?limit=1`,
        { redirect: 'manual', headers: { Authorization: `Bearer ${token}` } }
      ).catch(() => undefined);
      if (!response?.ok) {
        databaseFailure =
          response?.status === 401 || response?.status === 403 ? 'trust_auth' : 'connectivity';
      }
      checks.push({
        id: 'database-api',
        status: response?.ok ? 'ok' : 'fail',
        message: !response
          ? 'Benchmarking API is unreachable.'
          : response.ok
            ? 'Benchmarking API is reachable.'
            : `Benchmarking API returned HTTP ${response.status}.`,
      });
    } else {
      checks.push({
        id: 'database-api',
        status: 'skip',
        message: databaseApi
          ? 'Set --db-token or QUENT_OPEN_TOKEN to probe the Benchmarking API.'
          : 'Set --db-api-base-url or QUENT_OPEN_API_BASE_URL to probe the Benchmarking API.',
      });
    }
    checks.push({
      id: 'database-token',
      status: token ? 'ok' : 'warn',
      message: token ? 'Benchmarking token is configured.' : 'No Benchmarking token is configured.',
    });
  } else {
    checks.push({
      id: 'database',
      status: 'skip',
      message: 'Pass --db-run to check Benchmarking API connectivity.',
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
    const localApiFailed = checks.some(
      check => check.id === 'local-api' && check.status === 'fail'
    );
    process.exitCode =
      cliExitCodes[localApiFailed ? 'connectivity' : (databaseFailure ?? 'internal')];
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
    description: 'Enable the Benchmarking API probe without loading the run.',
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
