# Implementation plan: 038 `rt:log`

**Branch**: `038-rt-log` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript API, generated field encoders, ring buffers and a flusher thread in Rust.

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
std/log/{mod.ts, logger.ts, config.ts, tests/}
crates/rt-std-log/src/{ring.rs, flusher.rs, format.rs, rotate.rs}
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
