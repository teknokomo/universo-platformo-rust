# Universo Platformo Rust

[Русская версия](README-RU.md)

Universo Platformo is a modular platform for designing, operating and evolving organizations, digital services, operational processes, knowledge spaces and, in the longer term, robot-assisted production. Its scope includes ERP-class and CMS capabilities, Universo Kiberplano for coordinated planning and execution, and Universo MMOOMM for virtual worlds, simulations and digital twins.

## Project status

[Universo Platformo React](https://github.com/teknokomo/universo-platformo-react) is the primary, actively developed reference implementation, based on React, Express, TypeScript and Supabase (PostgreSQL). It defines the current platform functionality and provides the baseline for alternative implementations.

This repository is for an independent implementation of Universo Platformo in Rust. For Collections 0.1.0, the desktop stack is **Tauri 2 + a TypeScript/DOM frontend + Rust domain/runtime crates**, selected by [ADR 0002](docs/adr/0002-tauri-for-v0.1.0.md). Dioxus comparison, mobile acceptance, and database/ORM research are deferred; they are not 0.1.0 promises. The target desktop images remain Windows 10 22H2 x64 and Ubuntu 26.04 LTS x64, subject to the release checks documented under `docs/releases/`. The earlier Yew / Actix Web direction is not binding. The React implementation is a behavioral reference; its package structure and formats are not assumed to be compatible.

## Development objectives

- Reproduce the current platform's functionality and externally observable behavior using the target technology stack.
- Study the reference implementation, its domain models, APIs, permissions, persistence, migrations and tests before designing each module.
- Maintain functional and data compatibility wherever shared contracts require it, while adopting the target stack's established engineering practices.
- Track the reference revision and verify parity incrementally through documented acceptance criteria and tests.
- Maintain English and Russian documentation.

## Development workflow

Work is specification-driven: accepted behavior lives in `docs/specs/`, one proposed outcome is tracked in `docs/changes/`, technical choices live in `docs/adr/`, and confirmed regressions link to checks in `docs/invariants/`. See [Agent instructions](AGENTS.md) and [the workflow](docs/engineering-workflow.md).

The accepted implementation slices are documented in `docs/changes/`. The v1 metahub and distribution-package contracts are validated in `crates/metahub-contract` and `crates/distribution-package`. Ubuntu native smoke passes; release preparation builds a Debian package and a Windows x64 NSIS installer with the WebView2 offline installer configured. Both packaged-target acceptance and cross-OS restore still need the checks listed in `docs/releases/0.1.0.md`. Browser previews are not desktop evidence.

### Collections MVP test path

The 0.1.0 release candidate includes the Rust local catalog runtime, validated v1 package creation/installation, and the selected Tauri + TypeScript UI.

```sh
cd prototypes/tauri
pnpm dev
```

This opens the **browser preview**, backed by IndexedDB. Its JSON backup is preview-only; it does not install ZIP packages and is not the native desktop storage/backup format. The desktop app saves `.upbackup` files to the user's Downloads directory. Build the frontend with `pnpm build`; use `pnpm tauri:dev` for native development. On Ubuntu, create a release Debian bundle with `pnpm tauri:bundle:linux`. On Windows, cross-build the NSIS installer with `pnpm tauri:build:windows`; that installer is configured to include the WebView2 offline installer. These commands produce release candidates until the target-specific checks in `docs/releases/0.1.0.md` pass.

Run the Linux native UI smoke scenario (package installation/rejection, built-in and metahub-added preset forms, collection/item with two photos, viewer, photo delete/restore, search, backup/restore and restart):

```sh
cd prototypes/tauri
sudo apt install webkitgtk-webdriver xvfb xauth
cargo install tauri-driver --locked
pnpm test:e2e:linux
```

The test uses `WebKitWebDriver` and an isolated temporary app-data/download directory, which it removes after a successful run. It opens the native application on a virtual X display, so it does not show a window on your desktop. For interactive debugging on your desktop, run `pnpm test:e2e:linux:visible`.

To cross-build the Windows NSIS installer from Linux (the result still requires a Windows 10 test):

```sh
sudo apt install clang llvm lld nsis
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin --locked
cd prototypes/tauri
pnpm tauri:build:windows
```

The installer is emitted under `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/`. This cross-build path creates an NSIS `.exe`; MSI creation requires Windows.

Create a validated distribution package from the repository root:

```sh
cargo run --manifest-path crates/distribution-package/Cargo.toml --bin upkg -- \
  distribution metahubs/collections-basic/metahub.json /path/to/collections.upkg
```

The package can be installed from the desktop application. Linux native smoke passed; Windows installation and cross-OS restore remain release gates. The Windows NSIS package is unsigned; SmartScreen and publisher-trust behavior are not covered by this MVP.

On Ubuntu, install Tauri's native build dependencies (including the package that supplies `gobject-2.0.pc`) before running the desktop prototype:

```sh
sudo apt update
sudo apt install build-essential pkg-config libglib2.0-dev libgtk-3-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
  libssl-dev libxdo-dev curl wget file
pkg-config --modversion gobject-2.0
```

For Windows development, install Microsoft C++ Build Tools with **Desktop development with C++** and ensure the WebView2 Runtime is available. These are build prerequisites, not application binaries.

## Related projects

- [Universo Platformo React](https://github.com/teknokomo/universo-platformo-react) — primary reference implementation.
- [Universo MMOOMM PlayCanvas](https://github.com/teknokomo/universo-mmoomm-playcanvas) — MMOOMM product repository.
- [Universo Platformo React Contracts](https://github.com/teknokomo/universo-platformo-react-contracts) — shared contracts for the current Platformo/PlayCanvas integration. Review their scope before adopting them in other implementations.

Project website: [universo.pro](https://universo.pro).
