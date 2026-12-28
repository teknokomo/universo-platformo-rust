# `universo-collections-runtime`

Renderer-independent local runtime for Collections. It owns collection and physical-specimen records, validates values against a metahub, stores copied photos, applies declarative distribution packages, and creates/restores a separate user-backup ZIP format.

The host provides the per-user app-data directory and the initial built-in metahub/application descriptor:

```rust
let store = CatalogStore::open(data_dir, metahub_json, application_descriptor)?;
```

The runtime holds an exclusive profile lock while open. `catalog-state.json` commits installation metadata and user records together; immutable metahubs and photos remain separate files. The portable `.upbackup` v2 contains the active metahub, application descriptor, records and referenced photos. Restore can activate the backed-up revision on a clean profile or an advanced profile and rejects differing content under an already registered revision. Earlier development profiles and v1 backups have no migration path.

Run its focused tests:

```sh
cargo test --manifest-path crates/collections-runtime/Cargo.toml
```
