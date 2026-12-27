import { constants } from 'node:os';

export const UNSUPPORTED_MESSAGE = 'rcalc supports Linux x64 (glibc) and Windows x64.';

const PACKAGES = new Map([
  ['linux x64', 'rcalc-gui-linux-x64'],
  ['win32 x64', 'rcalc-gui-win32-x64'],
]);

/** The npm package holding the binary for a system, or null if there is none. */
export function platformPackage(platform, arch) {
  return PACKAGES.get(`${platform} ${arch}`) ?? null;
}

/** True on Linux without glibc (such as Alpine), given Node's diagnostic report header. */
export function lacksGlibc(platform, header) {
  return platform === 'linux' && !header.glibcVersionRuntime;
}

/**
 * What to tell the user when rcalc fails on Linux with a glibc older than 2.35, which the binary
 * is built for, or null if glibc is not the likely cause.
 */
export function oldGlibcMessage(platform, header) {
  if (platform !== 'linux' || !header.glibcVersionRuntime) {
    return null;
  }
  const [major, minor] = header.glibcVersionRuntime.split('.').map(Number);
  if (major > 2 || (major === 2 && minor >= 35)) {
    return null;
  }
  return `rcalc needs glibc 2.35 or later, and this system has ${header.glibcVersionRuntime}. Update your Linux distribution and try again.`;
}

/** The exit code for a finished child. A signal maps to 128 + its number, as in shells. */
export function exitCode({ status, signal }) {
  if (signal !== null) {
    return 128 + constants.signals[signal];
  }
  return status;
}
