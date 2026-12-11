# Quickstart: 007 Type checker

```sh
cargo test -p rtc-types
cargo xtask tsc-agree               # agreement on both corpora
cargo xtask tsc-agree --select      # recompute the conformance selection
cargo bench -p rtc-types check_modules_200
```
