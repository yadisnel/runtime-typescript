# Implementation plan: 050 `rt:mail`

**Branch**: `050-rt-mail` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript API over an SMTP state machine and MIME builder in Rust.

## Technical context

- Languages: rt TypeScript and Rust.
- Testing: Mailpit in Docker.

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
std/mail/{mod.ts, smtp.ts, render.ts, components.tsx, queue.ts, tests/}
crates/rt-std-mail/src/{address.rs, header.rs, mime.rs, dkim.rs, smtp.rs}
fuzz/targets/smtp_replies.rs
```

## Performance budget

SC-003.

## Complexity tracking

None.
