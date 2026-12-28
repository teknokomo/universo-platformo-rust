# Tasks: distribution-package-v1

| ID | Task | Scenarios | Status / evidence |
|---|---|---|---|
| TASK-PKG-001 | Define and parse the strict root manifest and application descriptor. | SCN-COLL-014, SCN-COLL-015, SCN-COLL-016 | [x] Verified: strict typed manifest and profile tests pass. |
| TASK-PKG-002 | Inspect ZIP entries in memory; enforce names, profile, bounds, metahub references, CRC, and SHA-256. | SCN-COLL-014, SCN-COLL-015, SCN-COLL-016 | [x] Verified: traversal, noncanonical paths, extras, symlink/directory, bounded reads, size, CRC, digest, and reference rejection tests pass. |
| TASK-PKG-003 | Add profile and adversarial tests proving validation has no filesystem side effects. | SCN-COLL-014, SCN-COLL-015, SCN-COLL-016 | [x] Verified: 20 in-memory validator/builder tests pass; validator has no filesystem writes and the package CLI emits validated ZIPs. |
