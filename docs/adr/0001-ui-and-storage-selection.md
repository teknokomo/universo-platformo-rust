# ADR 0001: Hold UI and storage selection until a bounded bake-off

- Status: **Accepted (decision is to defer product stack selection)**
- Date: 2026-12-28
- Related change: `collections-desktop-foundation`
- Renderer deferral is superseded for Collections 0.1.0 by [ADR 0002](0002-tauri-for-v0.1.0.md); storage and future-platform decisions remain deferred.

## Context

The research narrows desktop UI candidates to Tauri 2 with a TypeScript DOM frontend, and Dioxus with a Rust UI. The agreed targets are Windows 10 22H2 x64 (both WebView2 Evergreen-present and clean/no-runtime states) and Ubuntu 26.04 LTS x64. The host currently runs Ubuntu 26.04.1 LTS and has no detected `webkit2gtk-4.1` pkg-config module or Dioxus `dx` CLI. There is no Windows host or clean Windows image in this environment. Therefore research claims and browser previews cannot decide native packaging, accessibility, WebView behavior, or release performance.

Storage also has an unresolved tradeoff between JSON records with explicit query projections and a typed field-value model. No real catalog workload or implemented domain contract exists yet.

## Decision

Do not select a production renderer, ORM, server framework, or final record-storage layout from research alone. Keep candidate applications in isolated prototype directories and define a repeatable comparison. Keep domain concepts and metahub contract outside renderer-specific components. The experiment may record a provisional preference, but an accepted follow-up ADR is required before application architecture or dependencies depend on it.

## Experiment gate

1. Use the same deterministic 10,000-record dataset and the same list, search, filter, form, keyboard and photo-selection scenario in both candidates.
2. Record Ubuntu release/kernel, compiler/toolchain, framework versions, exact commands, cold/warm build times, first render, search p50/p95, package sizes and test results. Keep raw runs; report median and range, not a single best run.
3. Browser builds are used to compare iteration/rendering only; they do not prove a desktop build.
4. Native desktop builds and smoke tests are required on Windows 10 22H2 x64 with WebView2 present and absent, and the agreed Ubuntu 26.04 LTS x64 image before claiming desktop support. If an image is unavailable, the gate remains open.
5. Compare ORM only after the domain storage contract and query workload exist. Initial local prototype may use direct SQLite access behind a narrow storage boundary; do not choose an ORM by hypothetical cross-database compatibility.

## Consequences

- A short experiment is required before committing to one renderer.
- The first implementation can proceed on framework-independent package validation, metahub schema, storage contract tests and the local item walkthrough.
- Desktop installation claims remain explicitly blocked until native target images are exercised.
- No extra server or ORM dependencies are introduced for the experiment.
