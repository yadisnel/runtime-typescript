# Implementation plan: 005 Errors and exceptions

**Branch**: `005-errors-and-exceptions` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

The checker enforces the types (FR-001, FR-002); the lowering of 009 produces landing pads and the cleanup paths of
`finally` and `using`; Cranelift (012) and LLVM (052) emit `.eh_frame` and LSDA tables from the IR's exception edges;
`rt-abi` provides the personality routine, error construction with frame-pointer stack capture and lazy
symbolization; the HTTP server (033) and the server functions (044) map uncaught errors to responses.

## Technical context

- Language: Rust (`rt-abi`, `rtc-lower`), TypeScript (`std/lang/errors.ts` for the class bodies).
- Dependencies: the `libunwind.a` of the Rust toolchain's musl targets (D-048).
- Testing: corpus of 020, generated-code inspection for SC-002, microbenchmarks.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Only `Error` values thrown |
| II. One core | Complies | A failing request never stops a core |
| III. One compiler | Complies | Same tables from Cranelift and LLVM |
| IV. Linux | Complies | DWARF unwinding on both architectures |
| V. Batteries | n/a | |
| VI. Secure | Complies | No stack in release responses |
| VII. Verification first | Complies | |
| VIII. Performance | Complies | SC-002, SC-003 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rt-abi/src/unwind.rs          rt_personality, landing pad dispatch
crates/rt-abi/src/error.rs           construction, stack capture, lazy symbolization
crates/rt-abi/src/rejection.rs       unhandled rejection tracking per core
std/lang/errors.ts                   class bodies, toString
crates/rtc-lower/src/exceptions.rs   try, catch, finally, using lowering
```

## Performance budget

SC-002 (1 %), SC-003 (2 µs).

## Complexity tracking

None.
