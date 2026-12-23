# Implementation plan: 022 `rt:num`

**Branch**: `022-rt-num` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

The module is TypeScript over intrinsics the compiler lowers to native instructions; `decimal` is a class whose arithmetic is in
`rt-abi`, in Rust over 128-bit integers.

## Technical context

- Language: rt TypeScript and Rust intrinsics.
- Testing: programs of `crates/rtc-tests/std/num/`, operations on decimals, generated-code checks.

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
std/num/{mod.ts, convert.ts, parse.ts, ops.ts, decimal.ts, bigint.ts, errors.ts, types.ts, native.ts}
crates/rtc-lower/src/num_intrinsics.rs
crates/rt-abi/src/{decimal.rs, decimal_math.rs, decimal_entry.rs, wide.rs}
crates/rtc-tests/std/num/
crates/rt-abi/tests/{decimal.rs, data/}
```

## Performance budget

Integer operations cost their native instruction; `decimal` add under 10 ns.

## Complexity tracking

None.
