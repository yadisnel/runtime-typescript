# Specification 037: `rt:redis`, `rt:cache` and `rt:nats`

**Branch**: `037-rt-redis-cache-nats` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: the `rt:redis`, `rt:cache` row of section 12.1, section 9.4 (Redis or NATS behind broadcast channels); decision D-027.

## Summary

`rt:redis` is a RESP3 client for Redis and Valkey with automatic pipelining per core, pub/sub, streams, scripts,
transactions, Sentinel and Cluster. `rt:cache` has a per-core LRU and TTL cache with shared loads, memoization, and a
shared cache in Redis with a short local layer. `rt:nats` is a NATS client with request-reply, queue groups and
JetStream (streams, consumers, key-value). Both Redis and NATS back the cross-machine broadcast channels of 030.

## User stories

### Story 1: a cache per core (P1)

As a developer, I want `cache.local` and `getOrLoad` to keep hot data in memory without locks.

Independent test: 100 concurrent requests for a missing key on one core cause one load.

Acceptance scenarios:

1. Given 100 concurrent `getOrLoad("k", load)` on a core, then `load` runs once and all get its value.

### Story 2: Redis and NATS clients (P1)

As a developer, I want typed clients for the commands I use most and a raw `command` for the rest.

Independent test: the command suites against Redis 7, Valkey 8 and NATS 2.10 in Docker.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of the three contracts exists with its behaviour.
- **FR-002**: The Redis client implements RESP3, pipelines commands of the same core issued in the same reactor tick, and supports TLS, ACL authentication, Sentinel and Cluster.
- **FR-003**: `LruCache` is O(1) per operation with entry and byte limits and TTLs, per core; `getOrLoad` shares concurrent loads.
- **FR-004**: `cache.redis` serializes values with generated MessagePack codecs and adds a 1-second local layer.
- **FR-005**: The NATS client supports the core protocol with headers, queue groups, request-reply, reconnection and JetStream streams, pull consumers and key-value buckets.
- **FR-006**: Clients publish metrics and spans (053) and respect request signals.

### Success criteria

- **SC-001**: Every symbol has tests against the servers in Docker.
- **SC-002**: Redis `GET` throughput with pipelining at least 90 % of `redis-benchmark -P 16` on the same machine.
- **SC-003**: `LruCache.get` under 30 ns.

## Edge cases

- A Redis Cluster resharding during requests: `MOVED` and `ASK` redirections handled transparently.
- A NATS server restart: subscriptions resume after reconnection; JetStream consumers continue from their acknowledged sequence.
