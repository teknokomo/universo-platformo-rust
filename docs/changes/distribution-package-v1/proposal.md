# Change: distribution-package-v1

Status: **Accepted — implementation in progress**

## Problem

The accepted MVP spec requires two distinct installation profiles but does not yet define the ZIP root manifest or an executable-free validation boundary.

## Outcome

Provide a framework-independent validator that accepts a bounded v1 ZIP in memory and returns a verified metahub plus declarative application descriptor. It must reject malformed, unsafe, mismatched, unsupported, or corrupted packages before any filesystem write.

## Scope

- Root `manifest.json` with container version, package identity/revision, profile, required capabilities, metahub reference, optional v1 application descriptor, and payload manifest.
- Two profiles: `distribution` (application descriptor + exact metahub revision) and `metahub-only` (metahub only).
- One bounded JSON metahub payload at a canonical relative path, with a declared byte count and SHA-256.
- ZIP path, entry-count, size, CRC, profile, schema, capability, reference, and digest validation.
- An in-memory `ValidatedPackage` output only; no staging, activation, database writes, or UI integration.

## Non-goals

- Installing platform executables, third-party application code, or scripts from the package.
- Filesystem extraction, transaction/rollback, application activation, backups, runtime rendering, package signing, key management, and cross-platform desktop acceptance.
- Assets in v1 packages; the initial metahub is declarative JSON only.

## Format decisions

- `manifest.json` is the first ZIP file entry. The second and only payload entry is `payload/metahubs/{metahub_id}/{revision}/metahub.json`.
- A distribution package's application descriptor is declarative metadata in the root manifest. The installed platform supplies the built-in application runtime; package data cannot introduce executable code.
- The package manifest, application descriptor, metahub schema, and user-data schema carry separate version identities.
- v1 accepts only `stored` or `deflated` ZIP entries supported by the selected reader; encrypted, symlink, directory, extra, or duplicate entries are rejected.
- Limits: archive 4 MiB; root manifest 64 KiB; one metahub payload 256 KiB; exactly two ZIP file entries. These are v1 safety limits, not performance claims.

## Exit gate

Both profiles pass positive tests; unsupported profiles/capabilities, unsafe paths, duplicates, size mismatches, bad CRC/digest, and cross-revision references fail without writing files. Installer staging remains a separate follow-up slice.
