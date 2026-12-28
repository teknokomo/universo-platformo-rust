# Collections UI bake-off prototypes

Tauri 2 + TypeScript is selected for Collections 0.1.0 by `docs/adr/0002-tauri-for-v0.1.0.md`. Dioxus remains an isolated research prototype for follow-up; no Dioxus runtime comparison or mobile support is claimed.

## Shared fixture

Generate the identical synthetic 10,000-record input with:

```sh
python3 prototypes/shared/generate_fixture.py
```

The generated `prototypes/shared/benchmark-items.jsonl` is a test input, not catalog data. It is intentionally shared between both candidates. The current file's SHA-256 and the experiment state are recorded in [`benchmark-log.md`](benchmark-log.md).

## Tauri + TypeScript

From `prototypes/tauri/`:

```sh
pnpm install
pnpm build
pnpm tauri dev
```

`pnpm build` type-checks TypeScript and bundles the browser UI. A successful browser build or preview does **not** prove the native desktop target; the Tauri Rust host also requires the target OS's WebView and native development libraries.

`pnpm install` passes with `pnpm-workspace.yaml` allowing `esbuild` and explicitly denying the unused optional `edgedriver`/`geckodriver` scripts. `pnpm test:e2e:linux` builds and drives the native app through collection, photo, search, backup/restore and restart checks. It requires `tauri-driver`, `WebKitWebDriver`, `xvfb`, and `xauth`, and runs on a virtual X display. Use `pnpm test:e2e:linux:visible` to debug on an interactive desktop.

`benchmark.html` is a second Vite entry for the isolated 10,000-row UI comparison. It uses the same JSONL fixture as Dioxus and provides search, kind filtering, a transient item form, and multi-image filename selection. It is not the persistent catalog application.

Build the Ubuntu Debian package with `pnpm tauri:bundle:linux`. Cross-build the Windows x64 NSIS installer with `pnpm tauri:build:windows` after installing the documented `cargo-xwin` and LLVM prerequisites. Windows packaging uses Tauri's WebView2 offline installer mode; the resulting installer still requires manual Windows 10 acceptance.

## Dioxus

The Rust source is in `prototypes/dioxus/`. The web-feature app passes `cargo check --manifest-path prototypes/dioxus/Cargo.toml --no-default-features --features web --target wasm32-unknown-unknown`. Installing `dx` exceeded this environment's 600-second command limit, so no Dioxus browser runtime is claimed yet. Native desktop builds additionally require the native Linux libraries.

## Comparison rules

- The shared fixture remains useful for regression checks; its timings do not select a future UI or establish a performance advantage.
- Measure repeated cold/warm builds and browser interactions on one recorded machine; retain raw runs and report median/range.
- Use a browser run only for UI iteration/rendering. Native support requires an install/launch smoke test on each agreed OS image.
- Do not choose storage, ORM, or server architecture based on this UI-only experiment.
- Both forms only demonstrate transient state. They do not persist records or copy image bytes and are not an MVP data implementation.
