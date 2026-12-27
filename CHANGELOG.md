# Changelog

All notable changes to rcalc are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

## [0.2.0] - 2026-12-20

### Added

- Prebuilt packages for Linux x64 and Windows x64: `npm install -g rcalc-gui` and `pip install rcalc-gui`. No Rust toolchain is needed.
- An app menu entry: a desktop entry on Linux, a Start menu shortcut on Windows. rcalc adds it on each start of a release build.
- `rcalc --remove-shortcut` removes the app menu entry. Run it before uninstalling.
- A Windows icon for the executable and the window.
- The window's app ID is `rcalc`, so desktop launchers group it with its menu entry.

### Changed

- Releases run on pushes to `master` and publish to crates.io, PyPI, npm and GitHub. A release happens only when `version` in `Cargo.toml` has no GitHub release yet.
- CI builds the packages and installs them on clean Linux and Windows runners.
- The package metadata lists the license as AGPL-3.0-only, matching the `LICENSE` file. 0.1.0 listed MIT.
- Building from source needs Rust 1.90 or later. 0.1.0 listed 1.85, which its dependencies don't support.
- Windows release builds no longer open a console window when started from the Start menu.

### Fixed

- When its window can't open, rcalc says so in the terminal and exits with an error. On Linux it kept running with no window.

## [0.1.0]

- First release, published to crates.io as `rcalc-gui`.
