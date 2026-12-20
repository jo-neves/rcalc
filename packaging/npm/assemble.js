// Builds the three npm package folders from the release binaries.
import { chmod, copyFile, mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const here = fileURLToPath(new URL('.', import.meta.url));
const root = join(here, '..', '..');

const { values } = parseArgs({
  options: { linux: { type: 'string' }, windows: { type: 'string' }, out: { type: 'string' } },
});
if (!values.linux || !values.windows || !values.out) {
  throw new Error('usage: assemble.js --linux <binary> --windows <binary> --out <dir>');
}

const cargo = await readFile(join(root, 'Cargo.toml'), 'utf8');
const version = cargo.match(/^version = "(.+?)"/m)?.[1];
if (!version) {
  throw new Error('no version found in Cargo.toml');
}

const shared = {
  version,
  license: 'AGPL-3.0-only',
  repository: { type: 'git', url: 'git+https://github.com/jo-neves/rcalc.git' },
};

const platforms = [
  { name: 'rcalc-gui-linux-x64', os: 'linux', binary: values.linux, file: 'rcalc', libc: ['glibc'] },
  { name: 'rcalc-gui-win32-x64', os: 'win32', binary: values.windows, file: 'rcalc.exe' },
];

/** Creates a package folder with its manifest, README and license. */
async function createPackage(manifest) {
  const dir = join(values.out, manifest.name);
  await mkdir(dir, { recursive: true });
  await writeFile(join(dir, 'package.json'), `${JSON.stringify(manifest, null, 2)}\n`);
  await copyFile(join(root, 'LICENSE'), join(dir, 'LICENSE'));
  await copyFile(join(here, 'README.md'), join(dir, 'README.md'));
  return dir;
}

for (const { name, os, binary, file, libc } of platforms) {
  const dir = await createPackage({
    name,
    description: `The rcalc binary for ${os} x64. Install rcalc-gui instead.`,
    ...shared,
    os: [os],
    cpu: ['x64'],
    libc,
  });
  await mkdir(join(dir, 'bin'), { recursive: true });
  await copyFile(binary, join(dir, 'bin', file));
  // CI artifacts lose the executable bit.
  await chmod(join(dir, 'bin', file), 0o755);
}

const main = await createPackage({
  name: 'rcalc-gui',
  description: 'Desktop calculator with history and themes. Installs the rcalc command.',
  ...shared,
  type: 'module',
  bin: { rcalc: 'launcher.js' },
  engines: { node: '>=18' },
  optionalDependencies: Object.fromEntries(platforms.map(({ name }) => [name, version])),
});
for (const file of ['launcher.js', 'platform.js']) {
  await copyFile(join(here, file), join(main, file));
}
await chmod(join(main, 'launcher.js'), 0o755);
