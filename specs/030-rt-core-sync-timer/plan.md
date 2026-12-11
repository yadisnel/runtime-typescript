# Implementation plan: 030 `rt:core`, `rt:sync` and `rt:timer`

**Branch**: `030-rt-core-sync-timer` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript modules over `rt-std-core`, which wraps the engine's `smp` and timers; the sendable check in the type checker.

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
std/core/  std/sync/  std/timer/
crates/rt-std-core/src/{smp.rs, broadcast.rs, timers.rs}
crates/rtc-types/src/sendable.rs
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
