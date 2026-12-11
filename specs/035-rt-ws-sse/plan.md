# Implementation plan: 035 `rt:ws` and `rt:sse`

**Branch**: `035-rt-ws-sse` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript APIs over the engine's WebSocket server and rt's HTTP client.

## Technical context

- Languages: rt TypeScript and Rust.
- Testing: Autobahn test suite (Apache-2.0) as a tool.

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
std/ws/{mod.ts, server.ts, client.ts, websocket.ts, tests/}
std/sse/{mod.ts, server.ts, client.ts, tests/}
crates/rt-std-http/src/ws.rs
fuzz/targets/{ws_frames.rs, sse_stream.rs}
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
