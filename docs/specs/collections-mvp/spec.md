# Collections MVP — proposed target behavior

Status: **Accepted baseline; implementation in progress.** Change proposals and scenarios are accepted. Target-image details and specialist catalog fields remain explicit follow-up decisions.

## REQ-COLL-001 — Local offline operation

The installed platform and Collections application SHALL run without a network connection after installation. No account, remote service, or external catalog SHALL be required for creating, viewing, searching, editing, backing up, or restoring local collection data.

## REQ-COLL-002 — Desktop distribution profiles

The MVP SHALL provide a desktop delivery for Windows 10 22H2 x64 and Ubuntu 26.04 LTS x64. Windows acceptance SHALL cover both an image with WebView2 Evergreen already present and a clean image without it. A delivery profile SHALL determine which applications are installed. Browser operation is an architectural target, not a supported MVP release target.

## REQ-COLL-003 — App and metahub installation relationship

An application delivery SHALL identify the exact metahub revision required by that application and SHALL install/register them together. The application SHALL not start against a missing or different revision. A metahub-only profile SHALL register its metahub revision without creating or activating an application.

## REQ-COLL-004 — Versioned declarative package

The new Rust distribution SHALL use one versioned ZIP container whose first file is a strict UTF-8 JSON `manifest.json` with `container_schema_version: 1` and explicit `distribution` or `metahub-only` profile. The only other file in v1 SHALL be the referenced metahub JSON at `payload/metahubs/{metahub_id}/{revision}/metahub.json`. The root manifest SHALL have `package_id`, `package_revision`, `profile`, `required_capabilities`, `metahub`, `application`, and `entries` properties. The metahub reference SHALL contain `id`, `revision`, and canonical `entry_path`; `entries` SHALL contain exactly one object with `path`, `size_bytes`, and lowercase hexadecimal `sha256`. The required capability values SHALL be `metahub.contract.v1` and, for a distribution profile, `application.descriptor.v1`; duplicates and unknown values SHALL be rejected. A distribution profile SHALL include an application descriptor with `schema_version: 1`, `id`, matching `metahub_id` and `metahub_revision`, and localized `labels`; a metahub-only profile SHALL omit or set `application` to null. The application descriptor is declarative metadata for a runtime supplied by the platform; v1 packages SHALL not contain application executables. Container, metahub model, application descriptor, and user-data schemas SHALL have separate version identities. Package contents SHALL be declarative; packages SHALL not execute embedded scripts, binaries, or arbitrary commands.

## REQ-COLL-005 — Validate, stage, and apply safely

The package validator SHALL validate identity, schema versions, declared capabilities, references, paths, declared sizes, ZIP CRC, and SHA-256 content integrity before returning payload bytes. V1 limits SHALL be 4 MiB per archive, 64 KiB for the root manifest, 256 KiB for the metahub payload, and exactly two file entries. Encrypted entries, directories, symlinks, duplicates, extra files, unsupported required capabilities, invalid/unsafe paths, conflicting identities, and over-limit packages SHALL be rejected with actionable typed diagnostics that the host UI can localize. The validator SHALL perform no filesystem writes. The installer SHALL stage files outside the active installation and activate a validated package as one recoverable operation. Reapplying an identical package SHALL be idempotent. A rejected or interrupted install SHALL leave the previous active revision and user data intact.

## REQ-COLL-006 — Metahub-driven runtime

The platform SHALL interpret a bounded declarative metahub contract and render the Collections app's navigation, list, detail, and form from that contract. Version 1 SHALL be UTF-8 JSON with `schema_version: 1`, a metahub ID, an immutable revision, a default locale, and 1–16 presets. A preset SHALL have a stable ID, localized labels, and 1–48 fields. A field SHALL have a stable ID, localized labels, one declared type, and explicit `required` and `searchable` flags. Supported field types SHALL be `text`, `integer`, `decimal`, `date`, `multiline`, `boolean`, and `images`.

The v1 document SHALL be at most 256 KiB; IDs SHALL be 1–64 lowercase ASCII characters using letters, digits, `-`, `_`, or `.`, beginning with a letter; the revision SHALL be a non-empty ASCII token of at most 64 bytes using letters, digits, `.`, `-`, `_`, or `+`. Locale tags SHALL be 2–35 ASCII bytes, with a 2–8-letter primary subtag and optional hyphen-separated 1–8-character alphanumeric subtags. There SHALL be at most eight locale labels per object, and each label SHALL be non-empty and at most 128 Unicode characters. Every localized-label map SHALL contain the default locale. Preset and field IDs SHALL be unique in their scope. Every preset SHALL declare a required, searchable `text` field with ID `name`. Unknown object keys and unsupported field types SHALL be rejected. The contract SHALL contain no executable script or command representation.

An additional valid preset that uses only supported contract capabilities SHALL change rendered labels/fields without a platform or application source-code change. Unknown required capabilities SHALL fail closed. The MVP SHALL not require a visual metahub editor.

## REQ-COLL-007 — Collection and physical specimen

The Collections application SHALL let a user create a collection and create, view, edit, and remove physical specimen records within it. A physical specimen SHALL have its own stable identity and SHALL remain distinct from another specimen with the same title, year, or issue description. Duplicate matching MAY warn but SHALL NOT silently merge or remove records. A shared catalogue issue entity is not required for MVP.

## REQ-COLL-008 — Preset fields and media

The metahub SHALL provide coin, banknote, and stamp presets using the same runtime. Common fields SHALL include a user-editable name, collection, optional date/year, notes, and one or more attached photos. Preset-specific fields SHALL be optional unless the accepted user walkthrough establishes a requirement. Photos SHALL be copied into application-managed storage and SHALL not depend on original source paths.

## REQ-COLL-009 — User-authored metahub

The initial metahub SHALL be authored as validated declarative project data by a developer or AI agent. The platform SHALL expose a clear validation/publication boundary that a future metahub-authoring application can use. The visual authoring application itself is out of MVP scope.

## REQ-COLL-010 — Search and accessible feedback

The user SHALL be able to search records by documented text fields and filter by collection and supported preset fields. The behavior of the Cyrillic `е`/`ё` pair SHALL be explicitly documented and consistent across supported targets. Lists and forms SHALL provide localized labels, keyboard-accessible core actions, associated validation feedback, and understandable empty, loading, and error states.

## REQ-COLL-011 — Backup and restore

The user SHALL be able to create a portable backup containing a consistent data snapshot, required owned media, and manifest identifying runtime and active metahub revisions. Restore SHALL validate the complete archive and its checksums before activation. Restore failure SHALL not replace existing data. Backup and distribution package formats SHALL remain distinct.

The desktop backup SHALL include the exact active declarative metahub and its application descriptor. Restore SHALL activate them with the data snapshot in one catalog commit and SHALL reject conflicting content for an already registered immutable revision. Catalog writes SHALL stay within the bounds of the portable backup format.

## REQ-COLL-012 — Acceptance evidence

Release acceptance SHALL include the same scenario set on the agreed Windows and Ubuntu target images. It SHALL record image/version/architecture, WebView2 availability and install mode where applicable, native dependency state, build and launch observations, and results of restart, backup, restore, keyboard, Cyrillic, and overflow checks. A browser-only run SHALL not be represented as native desktop acceptance.

## Scenarios

Accepted acceptance scenarios are `SCN-COLL-001` through `SCN-COLL-013` in `docs/changes/collections-desktop-foundation/scenarios.md` and `SCN-COLL-014` through `SCN-COLL-016` in `docs/changes/distribution-package-v1/scenarios.md`; they are maintained with this spec.

## Excluded from MVP

Visual editor, generic CSV import, web server, PostgreSQL runtime, cloud sync, multi-user accounts and permissions, external catalog sync, OCR/AI identification, arbitrary package code, marketplace, and byte compatibility with React JSON or ZIP exports.
