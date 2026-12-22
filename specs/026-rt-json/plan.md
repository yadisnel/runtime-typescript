# Implementation plan: 026 `rt:json`

**Branch**: `026-rt-json` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Generated per-type encoders and decoders over a SIMD scanner in Rust.

## Technical context

- Languages: rt TypeScript, Rust.
- Testing: JSONTestSuite (MIT), error corpus, benchmarks.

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
std/json/{mod.ts, value.ts, codec.ts, lines.ts, pointer.ts, tests/}
crates/rt-std-json/src/{scan.rs, arch/, read.rs, number.rs, string.rs, write.rs}
crates/rtc-lower/src/json_codegen.rs
fuzz/targets/{json_reader.rs, json_typed.rs}
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
