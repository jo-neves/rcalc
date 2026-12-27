#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';

import { getSystemErrorMap } from 'node:util';

import { UNSUPPORTED_MESSAGE, exitCode, lacksGlibc, oldGlibcMessage, platformPackage } from './platform.js';

const MISSING = "rcalc's program files are missing. Reinstall with: npm install -g rcalc-gui --include=optional";

/** Runs the platform binary with this process's arguments and returns its exit code. */
function run() {
  const name = platformPackage(process.platform, process.arch);
  const { header } = process.report.getReport();
  // npm skips the platform package on musl, so reinstalling would not help there.
  if (name === null || lacksGlibc(process.platform, header)) {
    console.error(UNSUPPORTED_MESSAGE);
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
    // The description, not `error.message`, which shows a code such as ENOENT.
    const reason = getSystemErrorMap().get(result.error.errno)?.[1] ?? 'unknown error';
    console.error(`We couldn't start rcalc: ${reason}. Reinstall rcalc-gui and try again.`);
    return 1;
  }
  const code = exitCode(result);
  // Only after a failure: the binary may still run on a slightly older glibc.
  const hint = code === 0 ? null : oldGlibcMessage(process.platform, header);
  if (hint !== null) {
    console.error(hint);
  }
  return code;
}

process.exitCode = run();
