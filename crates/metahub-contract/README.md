# `universo-metahub-contract`

Renderer-independent parser and validator for the declarative v1 metahub contract.

```rust
use universo_metahub_contract::MetahubManifest;

let manifest = MetahubManifest::parse(document_text)?;
```

Unknown object keys and field types fail parsing. Semantic checks return `ContractError` variants for bounds, IDs, locales, labels, and required `name` fields. The crate does not load files, execute package content, or depend on a UI framework.

Run the contract and fixture tests from the repository root:

```sh
cargo test --manifest-path crates/metahub-contract/Cargo.toml
```
