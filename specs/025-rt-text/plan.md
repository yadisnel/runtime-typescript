# Implementation plan: 025 `rt:text`

**Branch**: `025-rt-text` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript for formatting, builder and utilities; Rust for the DFA compiler and Unicode tables.

## Technical context

- Languages: rt TypeScript and Rust; `rt-cldr` and `rt-regex` (D-050, D-051).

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
std/text/{mod.ts, native.ts, format.ts, builder.ts, regex.ts, unicode.ts, items.ts, case.ts, slug.ts, layout.ts, html.ts,
          distance.ts, template.ts}
crates/rt-std-text/{src/{dfa.rs, dfa/, format.rs, html.rs, template.rs, unicode.rs}, data/html-references.txt}
crates/rtc-tests/std/text/   programs with their output
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
