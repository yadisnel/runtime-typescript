# Implementation plan: 044 Server functions

**Branch**: `044-server-functions` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

The compiler generates both sides of every server function from its declaration.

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
std/http/fn/{mod.ts, query.ts, action.ts, stream.ts, task.ts, csrf.ts, tests/}
crates/rtc-lower/src/server_fn.rs
std/ui/client/fn.ts
std/ui/forms.ts
std/http/fn/form_action.ts
std/jobs/{mod.ts, cron.ts, leader.ts, record.ts}
crates/rt-cli/src/cmd/jobs.rs
crates/rt-cron/
```

## Performance budget

SC-002.

Scheduled jobs: Leader election under 50 ms per run with a local backend.

## Complexity tracking

None.
