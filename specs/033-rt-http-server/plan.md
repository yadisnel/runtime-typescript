# Implementation plan: 033 `rt:http` server

**Branch**: `033-rt-http-server` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript API and router generation over the engine's HTTP/1.1 code and rt's HTTP/2 implementation in Rust.

## Technical context

- Languages: rt TypeScript and Rust.
- Testing: h2spec, conformance cases, e2e, benchmarks.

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
std/http/server/{mod.ts, ctx.ts, router.ts, middleware.ts, cookies.ts, cors.ts, compress.ts, security.ts, ratelimit.ts, static.ts, errors.ts, tests/}
crates/rt-std-http/src/{h1.rs, h2/, serve.rs}
crates/rtc-resolve/src/route_tree.rs
crates/rtc-types/src/application.rs
crates/rt-http-proto/
crates/rt-compress/
fuzz/targets/{h1_request.rs, h2_frames.rs, hpack.rs, cookies.rs, router_paths.rs}
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
