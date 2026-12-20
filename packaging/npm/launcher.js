#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';

import { exitCode, platformPackage } from './platform.js';

const MISSING = "rcalc's program files are missing. Reinstall with: npm install -g rcalc-gui --include=optional";

/** Runs the platform binary with this process's arguments and returns its exit code. */
function run() {
  const name = platformPackage(process.platform, process.arch);
  if (name === null) {
    console.error('rcalc supports Linux x64 and Windows x64.');
    return 1;
  }

  let manifest;
  try {
    manifest = createRequire(import.meta.url).resolve(`${name}/package.json`);
  } catch (error) {
    if (error.code !== 'MODULE_NOT_FOUND') {
      throw error;
    }
    console.error(MISSING);
    return 1;
  }

  const binary = join(dirname(manifest), 'bin', process.platform === 'win32' ? 'rcalc.exe' : 'rcalc');
  const result = spawnSync(binary, process.argv.slice(2), { stdio: 'inherit' });
  if (result.error) {
    console.error(`We couldn't start rcalc: ${result.error.message}. Reinstall rcalc-gui and try again.`);
    return 1;
  }
  return exitCode(result);
}

process.exitCode = run();
