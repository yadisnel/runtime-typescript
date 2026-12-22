# Implementation plan: 013 Linking and the executable

**Branch**: `013-linking-and-binary` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rtc-link` builds the input list, writes the extra sections as an object (`rt-object`), runs `rt-link` and writes the
`dist/` layout. The prebuilt libraries of both targets come from `cargo xtask toolchain` (058), which builds the runtime
crates for `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl` (and the glibc variants).

## Technical context

- Language: Rust; `rt-link` (D-048, D-065); musl objects from the pinned Rust toolchain's self-contained directory.
- Testing: link tests per option, `FROM scratch` runs, reproducibility across two containers, size checks.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | n/a | |
| II. One core | n/a | |
| III. One compiler | Complies | Same link for both back ends |
| IV. Linux | Complies | Both targets from any host |
| V. Batteries | Complies | Standard library inside the executable |
| VI. Secure | Complies | RELRO, now binding, no executable stack, static PIE |
| VII. Verification first | Complies | |
| VIII. Performance | Complies | SC-002, SC-004 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rtc-link/src/{lib.rs, inputs.rs, sections.rs, link.rs, manifest.rs, sbom.rs, licenses.rs, dist.rs}
crates/rt-start/                     `main` that _start calls (D-066)
crates/rt-runtime/src/start.rs      what an executable does before its cores start
crates/rt-link/
crates/rt-object/
crates/rt-dwarf/
```

## Performance budget

SC-002 (20 MB), SC-004 (80 ms).

## Complexity tracking

None.
