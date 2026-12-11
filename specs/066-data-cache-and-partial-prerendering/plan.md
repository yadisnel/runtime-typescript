# Implementation plan: 066 Data cache and partial prerendering

**Branch**: `066-data-cache-and-partial-prerendering` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Wrappers in TypeScript over per-core stores; the shell is produced by `comptime` and served by the HTTP server.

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
std/cache/data.ts
crates/rtc-lower/src/prerender.rs
crates/rtc-types/src/cache_check.rs
crates/rt-cli/src/cmd/build_static.rs
```

## Performance budget

SC-002.

## Complexity tracking

None.
