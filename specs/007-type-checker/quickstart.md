# Quickstart: 007 Type checker

```sh
cargo test -p rtc-types
cargo xtask tsc-agree               # agreement on both corpora
cargo xtask tsc-agree --select      # recompute the conformance selection
cargo xtask tsc-agree --match import export   # the cases whose name has one of the texts, with their findings
cargo xtask tsc-agree --record m1/symbols     # write the .expected file of a program of the rt corpus
cargo bench -p rtc-types check_modules_200
```
