# ADR 0002: Select Tauri for Collections 0.1.0

- Status: **Accepted**
- Date: 2026-12-28
- Supersedes: renderer deferral in ADR 0001, for the 0.1.0 release only
- Related change: `collections-desktop-foundation`
- Research: `universo-research/projects/universo-platformo/studies/2026-12-28-rust-collections-mvp/synthesis.md`

## Context

The 0.1.0 goal is one usable offline desktop catalog for a single collector, not a general UI-framework or database bake-off. The current Tauri 2 + TypeScript frontend has an Ubuntu native WebDriver scenario covering package installation, all three collection presets, local photos, search, backup/restore, and restart. A Windows x64 NSIS cross-build exists and the owner reports a basic Windows launch/workflow check. Neither the clean Windows/WebView2 matrix nor cross-OS restore has been accepted yet.

Dioxus has a shared 10,000-record prototype, passing host tests, and a passing wasm type-check. Its browser/desktop runtime was not exercised because two `dioxus-cli` installation attempts exceeded the environment's 600-second limit. Current browser timings are Tauri-only and are not comparative evidence. The existing research synthesis recommended Tauri as the first candidate and Dioxus as the reserve.

The local runtime already provides an explicit Rust storage boundary with atomic JSON state files and app-managed photo files. No ORM or database migration workload has been established.

## Decision

1. Ship the Collections 0.1.0 desktop implementation on **Tauri 2 with a TypeScript/DOM frontend and Rust domain/runtime/package crates**.
2. Keep the metahub contract declarative and renderer-independent. Do not move catalog rules or persistence into UI components.
3. Keep the current JSON state and managed media storage for 0.1.0. Add no ORM, SQL database, server framework, or database portability promise. Revisit SQLite and an ORM only after real query, migration, and catalog-size evidence.
4. Build the Windows x64 installer as NSIS with Tauri's WebView2 `offlineInstaller` mode so installation does not rely on downloading the runtime. The generated candidate is 287.48 MiB and contains a 295,200,992-byte offline WebView2 installer, materially larger than the documentation estimate. The size requires owner acceptance and the package still requires Windows acceptance on both runtime-present and clean/no-runtime images.
5. Build an Ubuntu 26.04 x64 Debian package. A raw executable or browser preview is not a substitute for testing the package installation.
6. Defer the paired Dioxus benchmark, mobile UI evaluation, and browser delivery to follow-up work. Tauri 2's documented mobile targets are not a 0.1.0 support claim.

## Release gate

This decision selects the implementation; it does not waive product acceptance. Do not publish 0.1.0 as a supported release until:

- the Linux package is inspected and its installed application passes the native smoke flow;
- the Windows installer is installed and exercised on Windows 10 22H2 x64 with WebView2 present and absent, including an offline install for the clean image;
- the owner confirms the common fields and core workflow with representative collection items;
- backup and restore, including photos, are verified between Windows and Ubuntu;
- keyboard, accessible labels, and overflow checks pass on the target desktop builds;
- release artifacts, checksums, and limitations are recorded.

Until then, artifacts are release candidates and platform support remains unverified.

## Consequences

- Tauri is the renderer for the 0.1.0 vertical slice; Dioxus no longer blocks that slice.
- Future mobile reuse remains possible through the renderer-independent Rust core, but requires a separate device and plugin acceptance plan.
- There is no 0.1.0 claim of database portability, online update, code signing, or browser delivery.
- The selected offline WebView2 installer materially increases the Windows download; its current measured size is recorded in the release checklist.
- ADR 0001's storage deferral remains in force; this ADR supersedes only its renderer-selection deferral for 0.1.0.
