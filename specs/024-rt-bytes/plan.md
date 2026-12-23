# Implementation plan: 024 `rt:bytes`

**Branch**: `024-rt-bytes` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript classes over arrays of bytes of the collector, which the engine reads into (D-082).

## Technical context

- Language: rt TypeScript and Rust.
- Testing: unit tests, timing statistics.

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
std/bytes/{mod.ts, bytes.ts, bytes_mut.ts, reader.ts, writer.ts, errors.ts, native.ts}
crates/rtc-tests/std/bytes/
crates/rtc-lower/src/shared_bytes.rs
crates/rt-abi/src/{shared_bytes.rs, byte_search.rs}
crates/rt-std-bytes/{src/shared.rs, tests/shared.rs, tests/lent.rs}
fuzz/targets/reader.rs
```

## Performance budget

SC-002.

## Complexity tracking

None.
