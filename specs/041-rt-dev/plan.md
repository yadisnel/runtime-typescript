# Implementation plan: 041 `rt dev`

**Branch**: `041-rt-dev` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

The `dev` subcommand drives the compiler, the watcher and process handover; the browser client is part of `std/ui/client`.

## Technical context

- Languages: Rust and rt TypeScript.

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
crates/rt-cli/src/{cmd/dev.rs, watch.rs, handover.rs}
crates/rtc-client/src/hmr.rs
std/ui/client/dev.ts
```

## Performance budget

SC-001.

## Complexity tracking

None.
