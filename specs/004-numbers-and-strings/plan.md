# Implementation plan: 004 Numbers and strings

**Branch**: `004-numbers-and-strings` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

The type rules live in the checker (`rtc-types`), the inference in the analysis (`rtc-analysis`), the operations in the
lowering and the runtime helpers in `rt-abi`: number formatting and parsing, string creation, the UTF-16 index,
UTF-16-order comparison and WTF-8 to UTF-8 conversion. The formatting algorithm is the shortest round-trip of
ECMAScript (Ryū-style digit generation written in Rust, measured against the reference engine with 10^7 values).

## Technical context

- Language: Rust for the checker rules and the runtime helpers.
- Testing: unit tests per helper, the corpora of 020, fuzzing of parsing and formatting against the reference engine.
- Platform: both targets; arm64 checked for `f32` rounding and overflow flags.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Every rule is valid TypeScript (aliases) |
| II. One core | Complies | Strings immutable; the lazy index is written once before the string is shared, or the string is per core |
| III. One compiler | Complies | Overflow behaviour is the only difference between builds and is specified |
| IV. Linux | Complies | |
| V. Batteries | n/a | |
| VI. Secure | Complies | Output always valid UTF-8 |
| VII. Verification first | Complies | Corpora before helpers |
| VIII. Performance | Complies | SC-002, SC-004 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rtc-types/src/numeric.rs        type rules, literal checks, widening
crates/rtc-analysis/src/int_infer.rs   integer inference (with 008)
crates/rt-abi/src/num_format.rs        ECMAScript number to string
crates/rt-abi/src/num_parse.rs         ECMAScript string to number
crates/rt-abi/src/string.rs            layout, creation, UTF-16 index, comparison, WTF-8 to UTF-8
crates/rt-abi/fuzz/                    parse and format fuzz targets
```

## Performance budget

- Number to string: under 40 ns per double on x86_64 at 3 GHz.
- UTF-16 index build: under 1 ns per byte.
- String comparison of ASCII strings: memcmp speed.

## Complexity tracking

The shared lazy index of a read-only string: literals and `comptime` strings get their index built at compile time, so
no shared string is ever written at run time.
