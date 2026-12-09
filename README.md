# rcalc

A simple desktop calculator with live results, history and themes, built with Rust and [GPUI](https://gpui.rs).

## Install

```sh
cargo install rcalc-gui
rcalc
```

On Linux, GPUI needs the development packages for xkbcommon, Wayland, XCB, Vulkan, fontconfig and ALSA (see `.github/workflows/ci.yml` for the exact list).

## Layout

One crate, `rcalc-gui`, installs the `rcalc` binary. `calc` holds the UI-free calculator engine.

## License

GNU Affero General Public License Version 3
