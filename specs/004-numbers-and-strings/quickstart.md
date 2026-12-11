# Quickstart: 004 Numbers and strings

```sh
cargo test -p rtc-types numeric
cargo test -p rt-abi string num_format num_parse
cargo xtask differential --corpus numbers,strings
cargo xtask fuzz rt-abi num_parse --time 600
```
