# Quickstart: 012 Cranelift code generation

```sh
cargo test -p rtc-codegen-cranelift
rt build --emit clif
cargo xtask strict-suite
```
