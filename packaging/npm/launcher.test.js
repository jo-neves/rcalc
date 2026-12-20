import assert from 'node:assert/strict';
import { test } from 'node:test';

import { UNSUPPORTED_MESSAGE, exitCode, lacksGlibc, platformPackage } from './platform.js';

test('detects Linux without glibc', () => {
  assert.equal(lacksGlibc('linux', {}), true);
  assert.equal(lacksGlibc('linux', { glibcVersionRuntime: '2.35' }), false);
  assert.equal(lacksGlibc('win32', {}), false);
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
