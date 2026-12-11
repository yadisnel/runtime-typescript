# Implementation plan: 060 FFI with Rust crates and C libraries

**Branch**: `060-ffi` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

A proc-macro crate for authors, a declaration reader in the compiler and crate building in the CLI.

## Technical context

- Languages: Rust.
- Dependencies: `syn`, `quote`, `proc-macro2` for `rt-export` only.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Every symbol has a static type |
| II. One core | Complies | State per core; nothing shared mutable |
| III. One compiler | Complies | Tests run in development and release builds |
| IV. Linux | Complies | Both targets |
| V. Batteries | Complies | Module of the standard library |
| VI. Secure | Complies | Inputs validated; errors with stable codes |
| VII. Verification first | Complies | Tests of each symbol before it |
| VIII. Performance | Complies | Budget below |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies |  |

## Structure

```text
crates/rt-export/  crates/rtc-ffi/src/{decl.rs, shim.rs, types.rs}
crates/rt-cli/src/crates.rs
```

## Performance budget

SC-002.

## Complexity tracking

None.
