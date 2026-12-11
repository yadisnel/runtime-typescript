# Implementation plan: 043 Islands and static pages

**Branch**: `043-islands-and-static-pages` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

The client emitter reads the IR of island functions; static pages reuse `comptime`.

## Technical context

- Languages: Rust and rt TypeScript; SWC codegen and minifier from `rtc-swc` (D-051).
- Testing: headless Chromium and Firefox in Docker.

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
crates/rtc-client/src/{emit.rs, props.rs, hmr.rs, web_globals.rs}
std/ui/client/{runtime.ts, hydrate.ts, load.ts, navigate.ts, dev.ts}
std/ui/island.ts
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
