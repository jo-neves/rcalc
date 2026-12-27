import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { UNSUPPORTED_MESSAGE, exitCode, lacksGlibc, oldGlibcMessage, platformPackage } from './platform.js';

test('detects Linux without glibc', () => {
  assert.equal(lacksGlibc('linux', {}), true);
  assert.equal(lacksGlibc('linux', { glibcVersionRuntime: '2.35' }), false);
  assert.equal(lacksGlibc('win32', {}), false);
});

test('explains a failure on a glibc older than the binary needs', () => {
  assert.match(oldGlibcMessage('linux', { glibcVersionRuntime: '2.31' }), /needs glibc 2\.35 or later.*has 2\.31/);
  assert.equal(oldGlibcMessage('linux', { glibcVersionRuntime: '2.35' }), null);
  assert.equal(oldGlibcMessage('linux', { glibcVersionRuntime: '3.0' }), null);
  assert.equal(oldGlibcMessage('linux', {}), null);
  assert.equal(oldGlibcMessage('win32', {}), null);
});

test('picks the package for supported systems only', () => {
  assert.equal(platformPackage('linux', 'x64'), 'rcalc-gui-linux-x64');
  assert.equal(platformPackage('win32', 'x64'), 'rcalc-gui-win32-x64');
  assert.equal(platformPackage('darwin', 'arm64'), null);
});

test('the unsupported-system message names the systems and the glibc requirement', () => {
  assert.equal(UNSUPPORTED_MESSAGE, 'rcalc supports Linux x64 (glibc) and Windows x64.');
});

test('passes on the exit status, and fails when a signal ends rcalc', () => {
  assert.equal(exitCode({ status: 3, signal: null }), 3);
  assert.equal(exitCode({ status: null, signal: 'SIGKILL' }), 137);
});

/** Copies the launcher to a new folder, so the test controls which packages it can find. */
function installLauncher(t) {
  const dir = mkdtempSync(join(tmpdir(), 'rcalc-launcher-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  for (const file of ['launcher.js', 'platform.js', 'package.json']) {
    copyFileSync(fileURLToPath(new URL(file, import.meta.url)), join(dir, file));
  }
  return dir;
}

const name = platformPackage(process.platform, process.arch);

test('the launcher says how to reinstall when the platform package is missing', { skip: name === null }, (t) => {
  const dir = installLauncher(t);
  const result = spawnSync(process.execPath, [join(dir, 'launcher.js')], { encoding: 'utf8' });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /npm install -g rcalc-gui --include=optional/);
});

// A shell script stands in for the binary, which Windows can't run.
test('the launcher passes on arguments and the exit status', { skip: name !== 'rcalc-gui-linux-x64' }, (t) => {
  const dir = installLauncher(t);
  const bin = join(dir, 'node_modules', name, 'bin');
  mkdirSync(bin, { recursive: true });
  writeFileSync(join(dir, 'node_modules', name, 'package.json'), '{}');
  writeFileSync(join(bin, 'rcalc'), '#!/bin/sh\necho "$1"\nexit 3\n');
  chmodSync(join(bin, 'rcalc'), 0o755);
  const result = spawnSync(process.execPath, [join(dir, 'launcher.js'), '--flag'], { encoding: 'utf8' });
  assert.equal(result.status, 3);
  assert.equal(result.stdout, '--flag\n');
});
