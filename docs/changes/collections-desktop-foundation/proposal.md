# Change: collections-desktop-foundation

Status: **Accepted — 0.1.0 release preparation in progress**

## Problem

The repository does not yet have a running, testable platform foundation. The first useful outcome is an offline collection catalog for one non-technical collector on Windows 10 and Ubuntu, without prematurely implementing a visual metahub editor or a server product.

## Outcome

Prepare a Tauri 2 + TypeScript desktop release candidate for the Collections application and its metahub; create coin, banknote, and stamp collections; add physical specimens with photos; find them after restart; and verify backup/restore across the agreed desktop targets before publishing 0.1.0.

## In scope

- A bounded, declarative metahub contract interpreted at runtime.
- A reusable collection/record list and form driven by that contract.
- Coin, banknote, and stamp presets without platform-specific entity types.
- A versioned ZIP distribution container with `distribution` and `metahub-only` profiles.
- Local-first storage, owned media, backup, restore, and non-destructive repeat installation.
- A Tauri 2 + TypeScript release application with Rust domain/runtime/package boundaries.
- Ubuntu Debian and Windows NSIS delivery artifacts, with offline WebView2 installation configured for Windows.
- Acceptance contracts and a fast, addressable test path.

## Out of scope

- Visual metahub/layout authoring, cloud sync, accounts, multi-user access, server hosting, PostgreSQL runtime, marketplace, React byte-compatible import, arbitrary package scripts, OCR, automatic identification, generic CSV import.
- A paired Dioxus bake-off, mobile runtime acceptance, ORM selection, and browser release. They are follow-up work and do not block the selected 0.1.0 implementation.

## Decisions and open questions

- Keep platform/domain/storage operations outside UI components; route future browser requests through a replaceable transport.
- Tauri is selected for 0.1.0 by ADR 0002. Its 10,000-record preview and native desktop workflow are evidence for the selected implementation, not a claim that it outperforms Dioxus.
- Accepted targets: Windows 10 22H2 x64 and Ubuntu 26.04 LTS x64. Windows acceptance covers WebView2 Evergreen present and absent.
- Open: exact Windows clean-image artifact, actual Windows installation, cross-OS restore, keyboard/accessibility acceptance, and the collector's preferred fields/search semantics.
- Keep current atomic JSON state and app-managed media for 0.1.0. SQLite/ORM is a separate evidence-driven decision; do not make a portability claim.
- The initial data entry uses only the accepted common fields until a real-item walkthrough confirms specialist fields.

## Exit gate

The Debian package passes Linux installation and native smoke; the NSIS package passes Windows 10 22H2 x64 installation and native smoke with WebView2 present and absent; data and media survive restart and cross-OS restore; a valid additional preset changes runtime form behavior without application-code edits; the owner confirms the common fields; and the selected stack and limitations are recorded in ADR 0002. Until unavailable target-image or owner checks are completed, the artifacts remain release candidates and this change is not archived as verified.
