# Acceptance scenarios: collections-desktop-foundation

These scenarios are accepted into `docs/specs/collections-mvp/spec.md` and are normative. Update both files together when their behavior changes.

## SCN-COLL-001 — Install the delivery profile

Requirements: REQ-COLL-001, REQ-COLL-002, REQ-COLL-003

Given a clean supported desktop with no platform data and no network connection\
When the user installs the delivery containing the Collections app and its metahub\
Then the platform opens offline, the Collections application is available, and it references the exact installed metahub revision.

## SCN-COLL-002 — Install a metahub without an application

Requirements: REQ-COLL-003, REQ-COLL-004

Given a valid package with the `metahub-only` profile\
When the user installs it\
Then the metahub revision is registered and no application entry is added to the launcher.

## SCN-COLL-003 — Reject unsupported and malformed packages without changes

Requirements: REQ-COLL-004, REQ-COLL-005

Given an installed application and known user data\
When the user selects a package with an unsupported required capability, invalid manifest, unsafe path, or unsupported version\
Then the package is rejected with a localized actionable error and the prior model, records, and media remain unchanged.

## SCN-COLL-004 — Repeat the same installation

Requirements: REQ-COLL-005

Given the exact distribution revision is already active\
When the user installs the same package again\
Then the operation reports that the revision is already installed and does not create duplicate applications, collections, records, or seed values.

## SCN-COLL-005 — Create a collection and a physical specimen

Requirements: REQ-COLL-006, REQ-COLL-007, REQ-COLL-008

Given the Collections application is open\
When the user creates a collection using the coin preset and adds an item with a name, year, and two local photos\
Then the saved physical specimen appears in that collection and its photos no longer depend on their original source paths.

## SCN-COLL-006 — Keep duplicate physical copies distinct

Requirements: REQ-COLL-007

Given an item already exists in a collection\
When the user adds a second physical specimen with the same issue/name and year\
Then both specimens remain individually editable and searchable; the app does not silently merge or delete either one.

## SCN-COLL-007 — Use one runtime with built-in and additional presets

Requirements: REQ-COLL-006, REQ-COLL-009

Given the stamp and banknote presets and a valid additional preset are present in the installed metahub\
When the user creates a collection from each preset and opens its specimen form\
Then the same runtime list and form display the declared fields and localized labels, including a field unique to the additional preset, without an application-code change.

## SCN-COLL-008 — Search after restart

Requirements: REQ-COLL-007, REQ-COLL-010

Given 10,000 records, including Cyrillic names and the documented `е`/`ё` test pair\
When the user searches, filters, restarts the app, and repeats the search\
Then results and filter semantics are deterministic, match the documented behavior, and the saved record remains available.

## SCN-COLL-009 — Back up and restore on another OS

Requirements: REQ-COLL-011

Given a catalog containing records and two photos under an updated metahub\
When the user transfers and restores its backup on the other supported OS, including on a profile without that revision\
Then records, both photo contents, and the exact active metahub match the backup; a conflicting immutable revision or failed verification leaves the current catalog intact.

## SCN-COLL-010 — Preserve user data while updating a model

Requirements: REQ-COLL-005, REQ-COLL-007, REQ-COLL-011

Given records and photos were created under an installed metahub revision\
When a compatible package adds an optional field and is installed, or an incompatible package cannot be migrated\
Then the compatible update preserves existing records and media, and the incompatible update is rejected without changing the active revision or user data.

## SCN-COLL-011 — Reach core actions with keyboard and understandable labels

Requirements: REQ-COLL-008, REQ-COLL-010, REQ-COLL-012

Given the user opens a localized list or form\
When they navigate using keyboard only and inspect controls with assistive technology\
Then focus order is usable, fields and actions have localized accessible names, validation is associated with its field, and empty/loading/error states are understandable.

## SCN-COLL-012 — Accept a valid v1 metahub contract

Requirements: REQ-COLL-006, REQ-COLL-009

Given a UTF-8 v1 metahub document with coin, banknote, and stamp presets, unique preset/field IDs, a Russian default locale, English and Russian labels, and valid common fields\
When the contract validator parses the document\
Then it returns a typed descriptor preserving the three coin, banknote, and stamp presets and their declared fields without needing renderer-specific code.

## SCN-COLL-013 — Reject invalid v1 metahub contracts

Requirements: REQ-COLL-005, REQ-COLL-006

Given a metahub document containing an unknown object key, unsupported field type, duplicate ID, missing default-locale label, or a value beyond a declared v1 limit\
When the contract validator parses the document\
Then it rejects the document with a specific validation error and does not execute or interpret unknown content.
