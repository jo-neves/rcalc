# rcalc

A simple desktop calculator with live results, history and themes, built with Rust and [GPUI](https://gpui.rs).

![App screenshot 1](./screenshots/1.png "App screenshot 1")
![App screenshot 2](./screenshots/2.png "App screenshot 2")

## Install

```sh
cargo install rcalc-gui
rcalc
```

On Linux, GPUI needs the development packages for xkbcommon, Wayland, XCB, Vulkan, fontconfig and ALSA (see `.github/workflows/ci.yml` for the exact list).

## Layout

A single crate, published as `rcalc-gui`, that installs the `rcalc` binary. Code is in `src/`, benchmarks in `benches/`; `src/calc` holds the UI-free calculator engine.

## CI and releases

CI runs when a pull request is opened, reopened or updated. Merging a pull request into `master` publishes to crates.io and creates the GitHub release, if `version` in `Cargo.toml` is new (commit the updated `Cargo.lock` with it).

## License

GNU Affero General Public License Version 3
