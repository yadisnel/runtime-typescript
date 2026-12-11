# Quickstart: 003 Strict language

```sh
cargo xtask strict-suite                 # every program, development build
cargo xtask strict-suite --release       # the same with LLVM (052)
cargo xtask strict-suite --row accepted-closures
cargo xtask strict-suite --code strict::dynamic-key
cargo xtask strict-suite --record        # writes every accepted/<row>.out with the pinned tsc and Node.js (Linux)
```
