# Binary Packages (npm and PyPI) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Install a prebuilt `rcalc` with npm or pip, and show it in the app launcher or Start menu after its first run.

**Architecture:** The app registers its own menu entry through a small `shortcut` module. maturin builds platform wheels; a Node script assembles one npm launcher package and two platform packages from the same release binaries. The release workflow builds both targets, then publishes.

**Tech Stack:** Rust 2024, GPUI 0.2.2, `windows` 0.61, `winresource`, maturin 1.16, Node 24 (`node:test`), GitHub Actions trusted publishing.

**Spec:** `docs/superpowers/specs/2026-12-19-binary-packages-design.md`

## Global Constraints

- Targets: Linux x64 (glibc) and Windows x64 only. The crate must still compile on macOS.
- Package name `rcalc-gui` everywhere; npm platform packages `rcalc-gui-linux-x64`, `rcalc-gui-win32-x64`; command `rcalc`.
- `Cargo.toml` is the only place the version is edited. First multi-registry release: `0.2.0`.
- Nothing compiles or downloads at install time. No source distribution on PyPI. No npm install scripts.
- A menu entry failure is logged and never stops the calculator.
- Release binaries use `--profile release-gui`. Linux builds run in an `ubuntu:22.04` container; the wheel tag is `manylinux_2_35`.
- Every package includes the AGPL-3.0 `LICENSE`.
- No `.unwrap()` outside tests. `cargo fmt`, `cargo clippy --all-targets -- -D clippy::pedantic`, and `cargo audit` pass.
- User-facing text follows `/home/user/repos/notes/dev/llm/rules/ux_voice-tone.md`; Node code follows `rules/nodejs-guidelines.md` in the same folder.
- Commits use Conventional Commits, with no Claude co-author.

## Review Focus

- Install path with spaces, `%`, `$`, or quotes: the entry still launches (Task 1).
- Non-ASCII Windows user name: the shortcut target is intact (Task 2).
- Package uninstalled without `--remove-shortcut`: Linux hides the dead entry through `TryExec` (Task 1).
- CI artifacts drop the executable bit: the npm Linux binary is still executable (Task 4).
- The binary is killed by a signal: the npm launcher doesn't report success (Task 4).

---

### Task 1: Linux menu entry

**Files:**
- Create: `src/shortcut/mod.rs`, `src/shortcut/linux.rs`, `assets/rcalc.svg` (original icon)
- Modify: `src/lib.rs` (`pub mod shortcut;`), `src/paths.rs`, `Cargo.toml` (`include` gets `"/assets/**"`)

**Interfaces:**
- Produces: `shortcut::install(data_dir: &Path, exe: &Path) -> io::Result<()>` (creates or updates; writes nothing if unchanged)
- Produces: `shortcut::remove(data_dir: &Path) -> io::Result<bool>` (`false` if there was no entry)
- Produces: `paths::user_data_dir() -> Option<PathBuf>` (`directories::BaseDirs::data_dir`)
- Other platforms than Linux and Windows: `install` does nothing, `remove` returns `Ok(false)`.

- [ ] **Step 1: Write failing tests** in `linux.rs`, using `tempfile::tempdir()`:
  - `install_writes_entry_and_icon`: files `applications/rcalc.desktop` and `icons/hicolor/scalable/apps/rcalc.svg` exist; the entry has `Type=Application`, `Name=rcalc`, `Icon=rcalc`, `Terminal=false`, `Categories=Utility;Calculator;`, `StartupWMClass=rcalc`, `Exec="/opt/rcalc"`, `TryExec=/opt/rcalc`.
  - `exec_escapes_reserved_characters`: for `/a b/100%/$x/"q"/rcalc`, assert the exact `Exec` line `Exec="/a b/100%%/\\$x/\\"q\\"/rcalc"` (file text), and that `desktop-file-validate` accepts the file when that tool is present.
  - `install_updates_a_changed_path`: install `/old/rcalc` then `/new/rcalc`; the entry contains `/new/` and not `/old/`.
  - `remove_deletes_both_files_and_reports_it`: `true` after install, `false` the second time.
  - `install_fails_when_data_dir_is_a_file`: returns `Err`.
- [ ] **Step 2:** `cargo test shortcut` — FAIL, functions not defined.
- [ ] **Step 3:** Implement. The icon is embedded with `include_str!`. Follow the Desktop Entry Specification quoting rules for `Exec`; `TryExec` is unquoted.
- [ ] **Step 4:** `cargo test shortcut` — PASS.
- [ ] **Step 5:** Commit `feat: add a Linux app menu entry`.

### Task 2: Windows shortcut and executable icon

**Files:**
- Create: `src/shortcut/windows.rs`, `assets/rcalc.ico` (from the SVG with `magick`, sizes 16, 32, 48, 256), `build.rs`
- Modify: `src/shortcut/mod.rs`, `Cargo.toml` (Windows-only `windows = "0.61"`, build-dependency `winresource`, `include` gets `"/build.rs"`)

**Interfaces:**
- Consumes/produces: the Task 1 `install` and `remove` signatures.

- [ ] **Step 1: Write failing tests** (`#[cfg(windows)]`):
  - `install_creates_start_menu_shortcut`: file `Microsoft\Windows\Start Menu\Programs\rcalc.lnk` under the temp dir.
  - `shortcut_keeps_non_ascii_target`: target in a folder named `José Ω x`; reading the link back returns the same path.
  - `install_updates_a_changed_path`, `remove_deletes_the_shortcut_and_reports_it`: as in Task 1.
- [ ] **Step 2:** Implement with `IShellLinkW` and `IPersistFile`. Each `unsafe` block has a `SAFETY` comment. Initialise COM on the calling thread and balance it. The icon comes from the executable.
- [ ] **Step 3:** `build.rs` embeds `assets/rcalc.ico` as resource ID 1 when the target is Windows (GPUI loads ID 1 for the window icon).
- [ ] **Step 4:** `cargo test` on Linux passes; `cargo check --target x86_64-pc-windows-msvc` passes if the local toolchain can do it. The Windows tests run in PR CI; report them as unverified until then.
- [ ] **Step 5:** Commit `feat: add a Windows Start menu shortcut`.

### Task 3: Wire into the app

**Files:**
- Create: `src/cli.rs` (declared in `src/lib.rs`)
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: Task 1 functions.
- Produces: `cli::wants_shortcut_removal(args: impl Iterator<Item = OsString>) -> bool`
- Produces: `cli::removal_message(result: &io::Result<bool>) -> String`

- [ ] **Step 1: Write failing tests** in `cli.rs`:
  - `detects_remove_shortcut_flag`: true for `["--remove-shortcut"]`, false for `[]` and `["--other"]` (program name already skipped).
  - `removal_messages`: `Ok(true)` → `Shortcut removed. Opening rcalc adds it again.`; `Ok(false)` → `There's no shortcut to remove.`; `Err` → starts `We couldn't remove the shortcut:` and ends `Check the folder's permissions and try again.`
- [ ] **Step 2:** `cargo test cli` — FAIL. Implement, then PASS.
- [ ] **Step 3:** In `main.rs`:
  - Handle the flag before logging and windows: print the message, exit 0, or 1 on `Err` or no data directory.
  - `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`; on Windows call `AttachConsole(ATTACH_PARENT_PROCESS)` before printing.
  - In release builds only (`!cfg!(debug_assertions)`), spawn a thread that runs `install` with `std::env::current_exe()`; log failures with `tracing::warn!`.
  - Set `WindowOptions::app_id` to `Some("rcalc".into())`.
- [ ] **Step 4:** Run `XDG_DATA_HOME=<scratch dir> cargo run --profile release-gui`, then the same with `-- --remove-shortcut`. Expected: entry created, then removed with the message above.
- [ ] **Step 5:** Commit `feat: register rcalc in the app menu`.

### Task 4: npm packages

**Files:**
- Create: `packaging/npm/launcher.js`, `packaging/npm/assemble.js`, `packaging/npm/launcher.test.js`, `packaging/npm/assemble.test.js`, `packaging/npm/README.md`

**Interfaces:**
- Produces: `launcher.js` exports `platformPackage(platform, arch) -> string | null` and `exitCode({status, signal}) -> number`; runs only when `require.main === module`.
- Produces: CLI `node packaging/npm/assemble.js --linux <binary> --windows <binary> --out <dir>` writing `<dir>/rcalc-gui`, `<dir>/rcalc-gui-linux-x64`, `<dir>/rcalc-gui-win32-x64`.

- [ ] **Step 1: Write failing tests** (`node:test`):
  - `platformPackage('linux','x64') === 'rcalc-gui-linux-x64'`, `('win32','x64') === 'rcalc-gui-win32-x64'`, `('darwin','arm64') === null`.
  - `exitCode({status: 3, signal: null}) === 3`; `exitCode({status: null, signal: 'SIGKILL'}) === 137`.
  - assemble: every `package.json` version equals the one in `Cargo.toml`; `rcalc-gui` has `bin.rcalc`, exact-version `optionalDependencies`, and no `scripts`; platform packages set `os` and `cpu`; every package has `LICENSE` and `repository.url` `git+https://github.com/jo-neves/rcalc.git`.
  - assemble: a Linux input with mode `0644` comes out `0755`.
- [ ] **Step 2:** `node --test packaging/npm/` — FAIL.
- [ ] **Step 3:** Implement with Node built-ins only. The launcher uses `spawnSync` with `stdio: 'inherit'`. Messages: unsupported system → `rcalc supports Linux x64 and Windows x64.`; missing package → `rcalc's program files are missing. Reinstall with: npm install -g rcalc-gui --include=optional`.
- [ ] **Step 4:** `node --test packaging/npm/` — PASS. Assemble from the local Linux build, `npm pack` both packages, install the tarballs into a scratch prefix with `--ignore-scripts`, and run `rcalc --remove-shortcut`.
- [ ] **Step 5:** Commit `build: add npm packages`.

### Task 5: Python wheel and package CI

**Files:**
- Create: `pyproject.toml`, `packaging/THIRD_PARTY_LICENSES`, `.github/workflows/build.yml` (reusable, `workflow_call`)
- Modify: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: `assemble.js` (Task 4).
- Produces: artifacts `wheel-linux`, `wheel-windows`, `npm-packages` (tarballs made by `npm pack`), `binaries` (`rcalc-linux-x64`, `rcalc-windows-x64.exe`).

- [ ] **Step 1:** `pyproject.toml`: maturin `>=1.16,<2`, name `rcalc-gui`, `dynamic = ["version"]`, `bindings = "bin"`, `profile = "release-gui"`, license files `LICENSE` and `packaging/THIRD_PARTY_LICENSES`.
- [ ] **Step 2:** `build.yml`: Linux job on `ubuntu-24.04` with `container: ubuntu:22.04` (install the compiler, `patchelf`, and the `ci.yml` packages), `maturin build --compatibility manylinux_2_35 --auditwheel repair`; Windows job `maturin build`; then a job that assembles and packs npm. Never `maturin sdist`.
- [ ] **Step 3:** List the Linux wheel's bundled libraries and put each one's license text in `THIRD_PARTY_LICENSES`. The job fails if a bundled library isn't named there.
- [ ] **Step 4:** Smoke jobs on clean runners: install the wheel with `pip` and the tarballs with `npm --ignore-scripts`, run `rcalc --remove-shortcut` and expect exit 0. On Linux also run the wheel's `rcalc` under `xvfb-run` with `mesa-vulkan-drivers` for 15 s; expect it still running and `window opened` in the log.
- [ ] **Step 5:** `ci.yml` calls `build.yml`. Check the YAML with `actionlint` if available; the run itself is verified on the PR.
- [ ] **Step 6:** Commit `ci: build and smoke-test binary packages`.

### Task 6: Release workflow, version, and docs

**Files:**
- Modify: `.github/workflows/release.yml`, `Cargo.toml`, `Cargo.lock`, `README.md`

**Interfaces:**
- Consumes: `build.yml` artifacts.

- [ ] **Step 1:** Trigger `push` on `master`; `MERGE_SHA` becomes `github.sha`. Keep the concurrency group.
- [ ] **Step 2:** Jobs: `build` (calls `build.yml`), then crates.io (existing steps), PyPI (`pypa/gh-action-pypi-publish` with `skip-existing: true`), npm (Node 24; skip each package if `npm view <name>@<version>` finds it; platform packages first), then GitHub release (create if missing, `gh release upload --clobber` the two binaries). PyPI and npm jobs have `id-token: write`.
- [ ] **Step 3:** Set version `0.2.0`; `cargo update -p rcalc-gui`.
- [ ] **Step 4:** README: npm and pip install commands, supported systems, runtime library packages (verify names by running the binary in clean Ubuntu and Fedora containers; if containers aren't available, say so), `rcalc --remove-shortcut` before uninstalling, updated CI/release section, and the owner's one-time setup: PyPI pending publisher; `0.0.0` npm placeholders; trusted publisher for workflow `release.yml`; merge within 48 hours; require pull requests on `master`.
- [ ] **Step 5:** `cargo fmt --all --check && cargo clippy --all-targets -- -D clippy::pedantic && cargo test && cargo audit && node --test packaging/npm/` — all pass.
- [ ] **Step 6:** Commit `ci: release to npm and PyPI` and `docs: describe binary installs`.
