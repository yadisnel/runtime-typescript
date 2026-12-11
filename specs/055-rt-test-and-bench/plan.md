# Implementation plan: 055 `rt:test`, `rt test` and `rt bench`

**Branch**: `055-rt-test-and-bench` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

A TypeScript test library and runner commands in the CLI.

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
std/test/{mod.ts, expect.ts, mock.ts, clock.ts, server.ts, bench.ts}
crates/rt-cli/src/cmd/{test.rs, bench.rs}
crates/rt-cli/src/coverage.rs
std/test/browser/
crates/rt-std-browser/src/{cdp.rs, bidi.rs, a11y.rs, diff.rs, trace.rs}
```

## Performance budget

SC-002.

Browser tests for applications: SC-005.

## Complexity tracking

None.
