# Contract: `cargo xtask differential`

```text
cargo xtask differential [--corpus <area,...>] [--generate <n>] [--seed <s>] [--release-only] [--keep]
```

Exit 0 when every program is `same` or a matching `divergence`; 1 otherwise, with each failing program, its diff and
the command to rerun it alone.
