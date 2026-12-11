# Implementation plan: 052 LLVM code generation

**Branch**: `052-codegen-llvm` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rtc-codegen-llvm` implements the back-end trait over `rtc-llvm-sys`, rt's own declarations of the LLVM-C API.

## Technical context

- Language: Rust; LLVM 21 through hand-written LLVM-C declarations (D-052).

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | n/a |  |
| II. One core | Complies |  |
| III. One compiler | Complies | Same IR as development builds |
| IV. Linux | Complies | Both targets |
| V. Batteries | n/a |  |
| VI. Secure | Complies |  |
| VII. Verification first | Complies |  |
| VIII. Performance | Complies | Budget below |
| IX. No third-party dependencies | Complies | LLVM is the one external component, through own bindings (D-052) |
| X. Nothing deferred | Complies |  |

## Structure

```text
crates/rtc-codegen-llvm/src/{lib.rs, types.rs, insts.rs, calls.rs, exceptions.rs, debug.rs, lto.rs, pgo.rs}
crates/rtc-llvm-sys/src/lib.rs
scripts/build-llvm.sh
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
