# `universo-distribution-package`

In-memory validator for the v1 declarative distribution ZIP. It does not extract or write files.

```rust
use universo_distribution_package::validate_package_archive;

let package = validate_package_archive(zip_bytes)?;
// Stage `package.metahub_bytes` only after all application-level install checks.
```

The validator checks package/profile schema, the exact metahub reference, ZIP entry shape and safe names, declared sizes, ZIP CRC, SHA-256, and the metahub contract. The installer remains responsible for staging and atomic activation.

Run package tests from the repository root:

```sh
cargo test --manifest-path crates/distribution-package/Cargo.toml
```
