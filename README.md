# rcalc

A simple desktop calculator with live results, history and themes, built with Rust and [GPUI](https://gpui.rs).

![App screenshot 1](https://raw.githubusercontent.com/jo-neves/rcalc/master/screenshots/1.png "App screenshot 1")
![App screenshot 2](https://raw.githubusercontent.com/jo-neves/rcalc/master/screenshots/2.png "App screenshot 2")

## Install

Prebuilt for Linux x64 (glibc 2.35 or later, such as Ubuntu 22.04) and Windows x64. No Rust needed.

```sh
npm install -g rcalc-gui   # Node.js 18 or later
# or
pip install rcalc-gui      # in a virtual environment, or use: pipx install rcalc-gui
```

Then run `rcalc`. After the first run, rcalc is also in your app launcher (Linux) or Start menu (Windows).

### Linux system libraries

Ubuntu and Debian:

```sh
sudo apt install libfontconfig1 libvulkan1 mesa-vulkan-drivers libwayland-client0 \
  libxcb1 libxkbcommon0 libxkbcommon-x11-0
```

Fedora:

```sh
sudo dnf install fontconfig vulkan-loader mesa-vulkan-drivers libwayland-client \
  libxcb libxkbcommon libxkbcommon-x11
```

The pip package includes its own copies of the XCB and xkbcommon libraries.

### Uninstall

Remove the app menu entry first, then the package:

```sh
rcalc --remove-shortcut
npm uninstall -g rcalc-gui   # or: pip uninstall rcalc-gui
```

On Windows, PowerShell and cmd return before `rcalc --remove-shortcut` prints its message, so run it in Git Bash or wait for the message before uninstalling.

### Build from source

```sh
cargo install rcalc-gui
```

This needs Rust 1.90 or later. On Linux, it also needs the development packages listed in `packaging/linux-build-deps.sh`.

## Layout

A single crate, published as `rcalc-gui`, that installs the `rcalc` binary. Code is in `src/`, benchmarks in `benches/`; `src/calc` holds the UI-free calculator engine. `packaging/` builds the npm and pip packages.

## CI and releases

CI runs when a pull request is opened, reopened or updated. It also builds the packages and installs them on clean runners.

A push to `master` releases to crates.io, PyPI, npm and GitHub if `version` in `Cargo.toml` has no GitHub release yet (commit the updated `Cargo.lock` with it). Nothing is published unless the CI checks pass on that commit. If a release fails partway, re-run it before merging anything else.

### One-time setup

1. On PyPI, [add a pending trusted publisher](https://pypi.org/manage/account/publishing/) for the project `rcalc-gui`: repository `jo-neves/rcalc`, workflow `release.yml`.
2. In the GitHub settings, require pull requests on `master`.
3. Just before the first release, publish a `0.0.0` placeholder by hand for each of `rcalc-gui`, `rcalc-gui-linux-x64` and `rcalc-gui-win32-x64`. In an empty folder per package:

   ```sh
   npm init -y && npm pkg set name=<package> version=0.0.0 && npm publish --access public
   ```

4. On npmjs.com, add a trusted publisher to each of the three packages: repository `jo-neves/rcalc`, workflow `release.yml`.
5. Merge the release within 48 hours, or npm expires the unused publisher settings.

## License

GNU Affero General Public License Version 3
