# `universo-collections-runtime`

Renderer-independent local runtime for Collections. It owns collection and physical-specimen records, validates values against a metahub, stores copied photos, applies declarative distribution packages, and creates/restores a separate user-backup ZIP format.

The host provides the per-user app-data directory and the initial built-in metahub/application descriptor:

```rust
let store = CatalogStore::open(data_dir, metahub_json, application_descriptor)?;
```

The runtime uses a JSON snapshot behind an atomic-replacement/recovery boundary. This is the MVP storage adapter, not an ORM or a final cross-database contract.

Run its focused tests:

```sh
cargo test --manifest-path crates/collections-runtime/Cargo.toml
```
