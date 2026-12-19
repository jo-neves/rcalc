# Binary packages on npm and PyPI, with an app menu entry

## Intent

People should be able to install rcalc with `npm` or `pip`, without Rust or compilation, and find it with their other apps. The assumed reason is to reach people who don't have Rust installed.

## Goals

- `npm install -g rcalc-gui` and `pip install rcalc-gui` install a prebuilt `rcalc` command.
- Installs work offline from a registry mirror and with npm install scripts disabled.
- After its first run, rcalc appears in the Linux app launcher or the Windows Start menu, with an icon.
- Merging a version bump into `master` releases to crates.io, npm, PyPI, and GitHub.

## Non-goals

- macOS, ARM, and musl builds.
- Native installers (MSI, deb, rpm, Flatpak) and code signing.
- Automatic updates.

## Anti-goals

- Any install path that compiles Rust. pip must not offer a source distribution.
- Downloading the binary after install.
- A failed menu entry stopping the calculator from opening.

## Constraints

- Targets: Linux x64 (glibc) and Windows x64.
- Linux users still need the GPUI runtime libraries (such as xkbcommon, XCB, Wayland, Vulkan, and fontconfig). The README gets a new list of runtime packages, checked on a clean system. ALSA isn't linked, so it isn't listed unless that check shows a need.
- Linux binaries are built in an `ubuntu:22.04` container on `ubuntu-24.04`, so they need only glibc 2.35. The `ubuntu-22.04` runner is removed on 17 April 2027. The wheel is tagged `manylinux_2_35`.
- Package name is `rcalc-gui` everywhere (`rcalc` is taken on npm). The command is `rcalc`.
- `Cargo.toml` is the only place the version is edited.
- Every package includes the AGPL-3.0 license.
- User-facing text follows the project's voice and tone rules.

## Approaches

1. **Binary inside the package (chosen).** Each registry serves only the build for the user's system. Works offline and without scripts. Needs one npm package per platform.
2. **Download from GitHub Releases on first run.** Simpler to publish, but needs a network connection and checksum checks, and often fails behind proxies.
3. **dist (cargo-dist).** Its npm installer downloads as in option 2, and it doesn't publish to PyPI (from memory, not verified).

For the menu entry, install-time hooks were rejected: wheels have none, and npm scripts are often blocked. rcalc adds the entry itself.

## Design

### PyPI

maturin with `bindings = "bin"` builds one platform wheel per target, containing the `rcalc` binary. PyPI requires manylinux compliance, so the Linux wheel bundles the linked libraries that manylinux doesn't allow (libxcb, libxkbcommon), with their license notices. The npm binary uses the system's copies. CI opens the wheel's window in a virtual display to check the bundled copies work.

### npm

- `rcalc-gui`: a small Node launcher exposed as `rcalc`. It runs the platform binary, passes arguments through, and returns its exit status.
- `rcalc-gui-linux-x64` and `rcalc-gui-win32-x64`: the binaries, limited by `os` and `cpu`, listed as exact-version `optionalDependencies`.
- If the platform package is missing, the launcher says which systems are supported and how to reinstall with optional dependencies.

### App menu entry

- On each start, release builds create the entry, or update it if the binary path changed. Debug builds don't.
- Linux: a `.desktop` file and icon under the user's XDG data directory. The window's app ID matches the file, so the launcher groups it correctly.
- Windows: a per-user Start menu shortcut with an icon.
- Errors are logged and the app carries on.
- `rcalc --remove-shortcut` deletes the entry and icon without opening a window, prints the result, and exits. Running rcalc again adds the entry back. The README tells users to run it before uninstalling.
- This also applies to `cargo install` users.
- Windows release builds use the GUI subsystem, so opening from the Start menu shows no console window. `--remove-shortcut` must still print in a terminal.
- A new, original icon is added to the repository.

### Release workflow

- The trigger changes from `pull_request_target` to `push` on `master`. npm and PyPI both reject trusted publishing from `pull_request_target`. A direct push with a new version would also release, so `master` should require pull requests.
- Builds run on Linux and Windows. Publishing starts only after both succeed.
- npm and PyPI use trusted publishing (no stored tokens). crates.io keeps its current token.
- Each registry is checked separately, so a re-run finishes a partial release.
- npm platform packages publish before `rcalc-gui`.
- The GitHub release gets the two binaries attached.
- Pull request CI also builds the wheels and npm packages, installs them, and checks that `rcalc` is present.

### One-time setup by the owner

- PyPI: add a pending trusted publisher for `rcalc-gui`.
- npm: publish a `0.0.0` placeholder of each of the three packages by hand, add their trusted publishers, then merge the release within 48 hours. Unused configurations [expire after that](https://github.blog/changelog/2026-10-02-unvalidated-npm-trusted-publishing-configurations-now-expire/).

The first release on all registries is `0.2.0`, because `0.1.0` is already released without this work.

## Testing

Unit tests cover the entry contents, paths with spaces, updating a changed path, removal, and the npm launcher's platform selection. Manual check: install from each package on Linux and Windows and open rcalc from the menu.

## Left to the builder

Crates for the shortcut, file layout for the packaging files, icon format details, and script language for assembling npm packages.
