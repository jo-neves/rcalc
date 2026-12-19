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

## License

GNU Affero General Public License Version 3
