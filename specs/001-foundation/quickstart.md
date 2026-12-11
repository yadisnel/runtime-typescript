# Quickstart: 001 Foundation

On Linux:

```sh
cargo xtask ci --quick
cargo xtask ci
```

On the owner's Mac:

```sh
scripts/test-linux.sh -- cargo xtask ci
scripts/test-linux.sh --target linux-arm64 -- cargo xtask test
```

To copy a crate of TeselaDB and register it:

```sh
cargo xtask import teseladb:crates/teseladb-hash --commit a89358192 --into rt-hash && cargo xtask check-deps
```
