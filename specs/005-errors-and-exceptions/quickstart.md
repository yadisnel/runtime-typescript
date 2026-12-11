# Quickstart: 005 Errors and exceptions

```sh
cargo test -p rt-abi unwind error rejection
cargo xtask differential --corpus exceptions
cargo xtask strict-suite --code strict::throw-non-error
```
