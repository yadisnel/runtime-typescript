# Implementation plan: 019 Language core

**Branch**: `019-language-core` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Write each member in strict TypeScript under `std/lang/` when it is generic and hot (arrays, iterators, collections,
promises, most of `String` and `Date`), and in Rust under `crates/rt-std-lang` when it needs Unicode tables, ICU,
regular expressions, number formatting or math functions. The methods of `String` that are entry points of 010
(`contracts/api-rt-abi.md`) are not written again: `std/lang/string.ts` calls them. Conformance comes from test262;
speed from 008's inlining.

## Technical context

- Languages: rt TypeScript and Rust; `rt-regex` (imported `regress`), `rt-cldr` and `rt-collation` (D-050, D-051).
- Testing: test262 selection, rt-specific tests, 020 corpora, benchmarks.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Only members compatible with fixed shapes |
| II. One core | Complies | Collections and weak references per core |
| III. One compiler | Complies | test262 in both builds |
| IV. Linux | Complies | |
| V. Batteries | Complies | The standard built-ins |
| VI. Secure | Complies | Regular expressions cancelled with their request |
| VII. Verification first | Complies | test262 first |
| VIII. Performance | Complies | SC-003, SC-004 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
std/lang/{array.ts, string.ts, collections.ts, number.ts, math.ts, promise.ts, json.ts, date.ts, regexp.ts,
          array_async.ts, iterator.ts, typed_arrays.ts, intl.ts, globals.ts, console.ts, errors.ts, native.ts}
crates/rt-std-lang/src/{string.rs, unicode.rs, math.rs, regexp.rs, intl.rs, date.rs}
crates/rt-std-lang/test262/selection.tsv
crates/rt-regex/
crates/rt-collation/
crates/rt-cldrgen/
crates/rt-cldr/
fuzz/targets/{json_parse.rs, regexp.rs, date_parse.rs, number_parse.rs}
```

## Performance budget

SC-003 and SC-004.

## Complexity tracking

None.
