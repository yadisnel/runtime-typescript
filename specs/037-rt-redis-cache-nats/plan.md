# Implementation plan: 037 `rt:redis`, `rt:cache` and `rt:nats`

**Branch**: `037-rt-redis-cache-nats` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript APIs over protocol state machines in Rust driven by the engine's sockets.

## Technical context

- Languages: rt TypeScript and Rust.
- Testing: servers in Docker.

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
std/redis/  std/cache/  std/nats/
crates/rt-std-redis/src/{resp3.rs, pipeline.rs, cluster.rs, sentinel.rs}
crates/rt-std-nats/src/{proto.rs, client.rs, servers.rs, nkey.rs, jetstream.rs, pull.rs, kv.rs}
fuzz/targets/{resp3.rs, nats_protocol.rs}
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
