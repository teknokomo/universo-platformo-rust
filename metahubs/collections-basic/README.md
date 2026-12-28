# Collections basic metahub

This is the initial declarative v1 input for the Collections application. The same runtime contract serves coin, banknote, and stamp presets. It currently uses only common fields: name, year, notes, and photos. Specialist fields remain open until the real-item walkthrough.

The document contains no scripts or executable content. Validate it with:

```sh
cargo test --manifest-path crates/metahub-contract/Cargo.toml
```
