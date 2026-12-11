# Implementation plan: 042 `rt:ui` and server rendering

**Branch**: `042-rt-ui-ssr` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

JSX is lowered by the compiler: server render functions per component, writing into the engine's response buffer.

## Technical context

- Languages: rt TypeScript and Rust.
- Reference for comparison: React 19 on Node 24 in `bench/`.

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
std/ui/{mod.ts, signals.ts, control.ts, head.ts, form.ts, server/stream.ts, tests/}
crates/rtc-lower/src/jsx_server.rs
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
