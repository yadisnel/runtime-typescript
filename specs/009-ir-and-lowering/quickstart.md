# Quickstart: 009 IR and lowering

```sh
cargo test -p rtc-ir -p rtc-lower
rt build --emit ir               # writes .rt/ir/<module>.ir
RT_IR_VERIFY=1 rt build          # verifier after every pass in a release compiler
```
