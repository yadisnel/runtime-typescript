# Implementation plan: 022 `rt:num`

**Branch**: `022-rt-num` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

The module is TypeScript over intrinsics the compiler lowers to native instructions; `decimal` arithmetic is TypeScript over 128-bit integer helpers in `rt-abi`.

## Technical context

- Language: rt TypeScript and Rust intrinsics.
- Testing: unit tests, decimal test cases, generated-code checks.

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
std/num/{mod.ts, convert.ts, ops.ts, decimal.ts, bigint.ts, tests/}
crates/rtc-lower/src/num_intrinsics.rs
crates/rt-abi/src/decimal.rs
```

## Performance budget

Integer operations cost their native instruction; `decimal` add under 10 ns.

## Complexity tracking

None.
