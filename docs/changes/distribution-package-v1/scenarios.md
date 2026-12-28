# Acceptance scenarios: distribution-package-v1

These scenarios are accepted into `docs/specs/collections-mvp/spec.md` and are normative.

## SCN-COLL-014 — Validate a distribution package

Requirements: REQ-COLL-003, REQ-COLL-004, REQ-COLL-005

Given a v1 ZIP containing a valid root manifest, a distribution profile with an application descriptor, and one metahub payload whose identity, revision, declared size, and SHA-256 agree\
When the validator reads the package\
Then it returns the typed application descriptor and validated metahub payload without writing to disk or executing package content.

## SCN-COLL-015 — Validate a metahub-only package

Requirements: REQ-COLL-003, REQ-COLL-004

Given a v1 ZIP with the `metahub-only` profile, no application descriptor, and one valid metahub payload\
When the validator reads the package\
Then it returns the validated metahub revision with no application descriptor.

## SCN-COLL-016 — Reject unsafe or inconsistent ZIP packages

Requirements: REQ-COLL-004, REQ-COLL-005

Given a package with an unsafe or unexpected path, duplicate/extra entry, unsupported capability, invalid profile relationship, declared-size mismatch, checksum mismatch, or content beyond a v1 limit\
When the validator reads the package\
Then validation fails with an actionable typed error, returns no `ValidatedPackage`, and performs no filesystem write.
