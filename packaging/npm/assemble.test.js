import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const PLATFORMS = ['rcalc-gui-linux-x64', 'rcalc-gui-win32-x64'];
const script = fileURLToPath(new URL('assemble.js', import.meta.url));
const cargo = readFileSync(new URL('../../Cargo.toml', import.meta.url), 'utf8');
const version = cargo.match(/^version = "(.+?)"/m)[1];

let dir;
const manifest = (name) => JSON.parse(readFileSync(join(dir, 'out', name, 'package.json'), 'utf8'));

before(() => {
  dir = mkdtempSync(join(tmpdir(), 'rcalc-npm-'));
  for (const name of ['linux', 'windows']) {
    writeFileSync(join(dir, name), name);
    chmodSync(join(dir, name), 0o644);
  }
  execFileSync(process.execPath, [
    script, '--linux', join(dir, 'linux'), '--windows', join(dir, 'windows'), '--out', join(dir, 'out'),
  ]);
});

after(() => rmSync(dir, { recursive: true, force: true }));

test('every package takes its version and metadata from the crate', () => {
  for (const name of ['rcalc-gui', ...PLATFORMS]) {
    const pkg = manifest(name);
    assert.equal(pkg.name, name);
    assert.equal(pkg.version, version);
    assert.equal(pkg.repository.url, 'git+https://github.com/jo-neves/rcalc.git');
    assert.ok(existsSync(join(dir, 'out', name, 'LICENSE')));
  }
});

test('the main package depends on exact platform versions and runs no scripts', () => {
  const pkg = manifest('rcalc-gui');
  assert.equal(pkg.bin.rcalc, 'launcher.js');
  assert.deepEqual(pkg.optionalDependencies, Object.fromEntries(PLATFORMS.map((name) => [name, version])));
  assert.equal(pkg.scripts, undefined);
});

test('platform packages are limited to their system', () => {
  assert.deepEqual([manifest(PLATFORMS[0]).os, manifest(PLATFORMS[0]).cpu], [['linux'], ['x64']]);
  assert.deepEqual([manifest(PLATFORMS[1]).os, manifest(PLATFORMS[1]).cpu], [['win32'], ['x64']]);
});

test('the Linux binary is executable even if the input was not', { skip: process.platform === 'win32' }, () => {
  assert.equal(statSync(join(dir, 'out', PLATFORMS[0], 'bin', 'rcalc')).mode & 0o777, 0o755);
});
