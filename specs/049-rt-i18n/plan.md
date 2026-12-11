# Implementation plan: 049 `rt:i18n`

**Branch**: `049-rt-i18n` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Message trees compiled at build time into per-locale tables.

## Technical context

- Languages: rt TypeScript and Rust; `rt-cldr` (D-050).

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
std/i18n/{mod.ts, messages.ts, format.ts, negotiate.ts, tests/}
crates/rtc-lower/src/i18n_check.rs
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
