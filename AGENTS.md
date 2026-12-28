# Agent instructions

## Product and source of truth

- Read `README.md` and `README-RU.md` for repository context.
- The Rust repository is a new implementation. The React repository is a behavioral reference, not a package layout, API, database, or ZIP compatibility contract unless a spec explicitly requires compatibility.
- `docs/specs/` defines accepted target behavior. A change proposal in `docs/changes/` is not accepted behavior until its scenarios are reviewed and merged into the relevant spec.
- `docs/adr/` records technical decisions. Do not treat an experiment or proposal as a decision.
- `docs/invariants/regression-registry.md` links confirmed user-facing regressions to normative rules and tests. Do not add a preference as an invariant without making it observable and testable.
- English spec files are normative. Update the matching Russian translation in the same change; it is informative and must not silently diverge.

## Change workflow

1. Read the relevant spec and inspect the corresponding behavior in the React reference at a pinned revision when parity is relevant.
2. Create or update one focused change directory under `docs/changes/<change-id>/`: proposal, Given/When/Then scenarios, and a short task list. Record unresolved product and architecture decisions explicitly.
3. Keep the change within one user-visible outcome. Do not implement deferred work merely because it appears in the platform vision.
4. Implement one vertical slice. Keep domain/runtime/storage boundaries independent of the selected UI renderer.
5. Run the fastest relevant check first. Run focused unit, contract, and UI checks for affected behavior. Do not repeat a full native build for a failure unrelated to the change; after two attempts with the same primary failure, reduce to a minimal reproduction and report the blocker.
6. When behavior is verified, update the normative spec and Russian translation, connect any confirmed regression to a test, and mark the change tasks complete. Do not archive an incomplete or unverified change.

## Technical guardrails

- Desktop targets are Windows 10 x64 and Ubuntu. Browser delivery is an architectural target, not an MVP release requirement.
- Until the UI bake-off ADR is accepted, keep UI prototypes isolated and do not let either framework become a core/domain dependency.
- The metahub is declarative input. Validate and interpret a bounded contract; never execute scripts from a package.
- Keep immutable metahub revisions separate from installed-application state, user records, and media.
- A distribution package and a user backup are different artifacts. Reject unsupported package capabilities rather than silently ignoring them.
- UI regression rules prefer accessible roles, labels, states, and design tokens. Use screenshot baselines only for stable visual properties that semantic checks cannot express.
- Do not add an ORM or server framework before a spec requires it. Database portability means isolated adapters plus conformance tests, not assuming SQL dialects are interchangeable.
- Never overwrite unrelated user changes. Do not commit secrets, machine-local measurements as universal claims, or generated build output.

## Verification

- `python3 scripts/check_spec.py` validates requirement/scenario/task traceability.
- For the selected Rust crate, run `cargo fmt --check` and the narrowest applicable `cargo test` or `cargo check`.
- For UI changes, run the focused browser scenario and check keyboard behavior, localized labels, empty/loading/error states, and horizontal overflow.
- Desktop release claims require a clean install and smoke test on each supported OS. A browser preview is not desktop evidence.

## Communication

- Reply to the user in Russian.
- Keep code, identifiers, and machine-readable contracts in English unless the contract explicitly defines localized display content.
- Explain the first failing command and environment limitation; do not hide failures behind retries.
