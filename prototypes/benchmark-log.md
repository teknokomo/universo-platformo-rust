# Collections 0.1.0 Tauri selection — implementation evidence

Status: **Tauri selected for 0.1.0 by ADR 0002**. Dioxus comparison and mobile research are deferred. This log is observational evidence from the available host, not a release claim.

## Environment and inputs

- Host: Ubuntu 26.04.1 LTS, x86_64; kernel `7.0.0-56-generic`.
- Rust: `rustc 1.95.0`, `cargo 1.95.0`.
- JavaScript: Node `v22.22.2`, pnpm `12.4.1`.
- Tauri candidate: `tauri 2.13.1`, `tauri-build 2.8.1`, Vite `7.3.8`, TypeScript `5.9.3` (lockfiles: `prototypes/tauri/src-tauri/Cargo.lock`, `prototypes/tauri/pnpm-lock.yaml`).
- Dioxus candidate: Dioxus `0.7.10` (lockfile: `prototypes/dioxus/Cargo.lock`).
- Shared fixture: 10,000 synthetic rows; SHA-256 `b40e28c17142142af6c18d8b637c97347e7355e937e56760e6d06bbd87f8649c`. The first two records form a deterministic `Ёлка`/`Елка` search pair.
- Agreed targets: Windows 10 22H2 x64 with WebView2 Evergreen present and absent, and Ubuntu 26.04 LTS x64. No Windows host/image is available here; this Ubuntu 26.04.1 host matches the selected Ubuntu target. Native Linux verification used WebKitGTK 2.52.6 and an interactive desktop session.

## Commands and outcomes

| Command / scenario | Outcome |
|---|---|
| `python3 scripts/check_spec.py` | Pass: 12 requirements, 16 scenarios, 15 tasks, 5 regression rules. |
| `cargo fmt --manifest-path <manifest>/Cargo.toml --check` for all three crates and both Rust prototypes | Pass. |
| `cargo check --manifest-path prototypes/dioxus/Cargo.toml` | Pass on the host. This is a Rust type-check, not a wasm/browser or desktop launch. |
| `cargo test --manifest-path prototypes/dioxus/Cargo.toml --no-default-features --features web` | Pass: 2 tests verify the shared 10,000-row fixture and case-insensitive `е`/`ё` normalization. |
| `cargo check --manifest-path prototypes/dioxus/Cargo.toml --no-default-features --features web --target wasm32-unknown-unknown` | Pass after the shared fixture and search changes. This still does not execute the browser scenario. |
| `pnpm build` in `prototypes/tauri/` | Pass: TypeScript check plus two Vite HTML entries. The benchmark JS bundle is 1,108.89 kB minified (111.95 kB gzip), including the embedded 10k fixture; Vite emits its >500 kB chunk advisory. |
| Tauri icon generation from the owner-provided `Logo 3.png` | Pass: source retained at `prototypes/tauri/src-tauri/app-icon-source.png` (SHA-256 `4db3b9308cef8951f1422746d7e9ab582b1849cca0b3e43b4954d0dc9b682716`); Tauri CLI generated PNG, ICO, ICNS, Windows tile, Android, and iOS icon variants. Only desktop formats are referenced by the 0.1.0 bundle config. |
| Tauri browser-preview UI smoke on an isolated `127.0.0.1:5174` origin | Pass: created a collection and record with two PNG byte payloads, opened the photo viewer, removed/restored a photo, searched `е`/`ё` and notes, exported/restored the preview JSON backup, reloaded and verified persistence, and checked no horizontal overflow or console errors. Test data was removed through the UI; this is browser-preview evidence only. |
| Tauri benchmark page at `/benchmark.html` on the same isolated origin | Pass: loaded all 10,000 shared records and rendered the first 100; `Россия` returned 2,500 and applying the coin filter returned 834; `елка` matched both `Ёлка` and `Елка`; unmatched search showed the empty state. A transient banknote form accepted two image filenames and added one in-memory row (10,001 total); Escape closed the dialog. No horizontal overflow or console errors on a fresh page. |
| Tauri preview, two fixture loads | Console observed `106.7 ms` and `51.9 ms` to fetch/parse/render 10,000 rows. These were incidental preview loads, not controlled cold/warm runs or comparable performance evidence. |
| Search + filter observation | `Россия`: 2,500 matches; then coin filter: 834; unmatched query: zero rows and visible empty state. |
| Add-item observation | In-memory list changed from 10,000 to 10,001 and displayed the submitted banknote fields. Reload persistence is intentionally not implemented in either spike. |
| Tauri benchmark page, five warm Vite-dev reloads in one Chromium session | Raw fixture-parse + initial filter/render observations: `59.4, 40.4, 44.3, 62.9, 55.9 ms` (median `55.9 ms`, range `40.4–62.9 ms`). These are warm preview reloads, not cold launches. |
| Tauri benchmark page, five repeated `Россия` case/whitespace variants | Raw search + filter + first-100-row render observations: `36.4, 35.9, 43.3, 37.0, 52.7 ms`; each returned 2,500 matches. Applying the coin filter to the final query took `34.0 ms` and returned 834. Measurements are renderer-instrumented dev-preview observations only. |
| Three successive `pnpm build` runs in `prototypes/tauri/` | Warm end-to-end build wall times: `1.829, 1.752, 1.814 s` (median `1.814 s`, range `1.752–1.829 s`). No clean/cold build run was made. |
| `pnpm test:e2e:linux` in `prototypes/tauri/` | Pass on Ubuntu 26.04.1 x86_64: built the native Tauri app and verified distribution install/reinstall, metahub-only registration, malformed-package rejection without changing records/photos, coin/banknote/stamp forms, two real photo payloads, viewer, photo delete/restore, `е/ё` and notes search, `.upbackup` creation/restore, restart, and a compatible metahub update that adds a fourth localized preset with a unique field. The test saves/edits that field, checks Escape dismissal and horizontal overflow, and isolates test data/Downloads under `/tmp/opencode`. |
| `cargo fmt --manifest-path prototypes/tauri/src-tauri/Cargo.toml --check` | Pass. |
| Windows NSIS package | Cross-build passes for the x86_64 MSVC app with `cargo-xwin 0.25.0`, Clang 21, LLD and NSIS 3.10. Tauri warns cross-platform compilation is experimental. The unsigned candidate is 301,449,840 bytes (287.48 MiB); `7z l` confirms it contains the 295,200,992-byte WebView2 offline installer and the app. SHA-256: `eb1ea999954921e1638ba527a1dd8a1f9342839cf3ea0436bdaa265d33d62417`. It has not been installed on Windows. |
| `cargo check --manifest-path prototypes/dioxus/Cargo.toml --no-default-features --features web --target wasm32-unknown-unknown` | Pass: Dioxus 0.7.10 web target type-checks. This does not execute the browser scenario. |
| Two `cargo install dioxus-cli --locked` attempts | Blocked: both exceeded the 600-second command limit while downloading/building CLI dependencies and exited 143; `dx` remains unavailable, so a Dioxus browser runtime was not run. Per the change workflow, no third identical attempt is planned. |
| Dioxus desktop runtime | Not run: the bake-off still lacks a native Dioxus build/launch scenario. |
| Windows 10 native install/launch | Not run: no Windows host or agreed clean image. The unsigned installer is ready for user acceptance. |

## Resolved experiment setup issue

The first Dioxus host check failed because the prototype disabled Dioxus default features without explicitly enabling its launch, macro, signals, hooks, and HTML features. The manifest now enables those explicitly; the subsequent host check passes.

The first Tauri Cargo resolution selected `cargo-platform 0.3.5`, which requires Rust 1.97 while this host has Rust 1.95. The application lockfile was updated to `cargo-platform 0.3.3` (compatible with the current compiler); native compilation then reached the distinct missing-GLib system dependency.

The initial `pnpm install` stopped with `ERR_PNPM_IGNORED_BUILDS` for `esbuild`. The workspace policy now permits the required `esbuild` build script while denying unused optional `edgedriver`/`geckodriver` scripts; a subsequent `pnpm install` passed.

The first Windows cross-build failed because `clang-cl` was absent. Installing the Ubuntu `clang` package supplied Clang 21 targeting `x86_64-pc-windows-msvc`; the subsequent NSIS cross-build completed. Cross-compilation does not establish Windows installation, WebView2, signing, or runtime behavior.

## Still required before publishing 0.1.0

- Complete clean Windows 10/WebView2 variants and cross-OS restore acceptance; the Ubuntu host matches the selected Ubuntu target.
- Complete Windows 10 native installer smoke on an agreed image with WebView2 present and absent. The Dioxus browser scenario is deferred and is not a 0.1.0 gate.
- Confirm real collector fields and the expected `е`/`ё` search behavior; the synthetic pair is now tested, but product semantics still need a collector walkthrough.
- Verify the selected Linux Debian package, cross-OS backup/restore, and keyboard/accessibility behavior on target desktop builds.
- Confirm common fields and `е`/`ё` semantics with the owner using representative items.
- Generate final artifact checksums and record them in the release notes. The current benchmark page is a development preview and not a release UI.
