# Quickstart: 002 Runtime engine

```sh
scripts/test-linux.sh -- cargo test -p rt-engine -p rt-runtime
scripts/test-linux.sh --no-io-uring -- cargo test -p rt-runtime
scripts/test-linux.sh --target linux-arm64 -- cargo test -p rt-engine -p rt-runtime
scripts/test-linux.sh -- cargo bench -p rt-engine
```

To compare with the source engine, from the same container:

```sh
cargo xtask engine-compare --source ../teseladb/teseladb --rounds 3
```
