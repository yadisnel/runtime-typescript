# Implementation plan: 027 `rt:encoding`

**Branch**: `027-rt-encoding` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript modules over SIMD kernels in Rust; proto parsing in the compiler.

## Technical context

- Languages: rt TypeScript and Rust.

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
std/encoding/{mod.ts, base64.ts, base32.ts, hex.ts, url.ts, csv.ts, msgpack.ts, protobuf.ts, utf16.ts, tests/}
crates/rt-std-encoding/src/{base64.rs, base32.rs, hex.rs, groups.rs, error.rs, arch/}
crates/rtc-comptime/src/proto.rs
crates/rt-encoding-core/
fuzz/targets/{base64.rs, base32.rs, hex.rs, csv.rs, msgpack.rs, protobuf.rs}
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
