# Implementation plan: 034 `rt:http` client

**Branch**: `034-rt-http-client` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript API over pools in Rust that reuse the HTTP code of 033.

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
std/http/client/{mod.ts, client.ts, jar.ts, tests/}
crates/rt-std-http/src/client/{pool.rs, h1.rs, h2.rs, proxy.rs}
fuzz/targets/{h1_response.rs, h2_client_frames.rs, set_cookie.rs}
```

## Performance budget

SC-002.

## Complexity tracking

None.
