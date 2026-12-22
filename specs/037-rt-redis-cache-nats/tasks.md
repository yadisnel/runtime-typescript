# Tasks: 037 `rt:redis`, `rt:cache` and `rt:nats`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/cache/tests/` with shared-load and eviction tests; fail first (FR-003)
- [ ] T002 [US2] `std/redis/tests/`: command suites against Redis 7, Valkey 8 and NATS 2.10 in Docker; fail first (FR-002, FR-005)

## Phase 2: the modules
- [ ] T003 [US1] `std/redis/` and `crates/rt-std-redis`: `redis.connect`, `Redis.prototype.get`, `Redis.prototype.getBytes`, `Redis.prototype.set`, `Redis.prototype.del`, `Redis.prototype.exists`, `Redis.prototype.expire`, `Redis.prototype.ttl`, `Redis.prototype.incr`, `Redis.prototype.incrBy`, `Redis.prototype.decr`, `Redis.prototype.mget`, `Redis.prototype.mset`, `Redis.prototype.hget` (FR-001, FR-002)
- [ ] T004 [US1] `std/redis/` and `crates/rt-std-redis`: `Redis.prototype.hset`, `Redis.prototype.hgetall`, `Redis.prototype.hdel`, `Redis.prototype.hincrBy`, `Redis.prototype.lpush`, `Redis.prototype.rpush`, `Redis.prototype.lpop`, `Redis.prototype.rpop`, `Redis.prototype.blpop`, `Redis.prototype.lrange`, `Redis.prototype.llen`, `Redis.prototype.sadd`, `Redis.prototype.srem`, `Redis.prototype.smembers` (FR-001, FR-002)
- [ ] T005 [US1] `std/redis/` and `crates/rt-std-redis`: `Redis.prototype.sismember`, `Redis.prototype.zadd`, `Redis.prototype.zrange`, `Redis.prototype.zrem`, `Redis.prototype.zscore`, `Redis.prototype.zincrBy`, `Redis.prototype.scan`, `Redis.prototype.publish`, `Redis.prototype.subscribe`, `Redis.prototype.psubscribe`, `Redis.prototype.xadd`, `Redis.prototype.xread`, `Redis.prototype.xreadgroup`, `Redis.prototype.xack` (FR-001, FR-002)
- [ ] T006 [US1] `std/redis/` and `crates/rt-std-redis`: `Redis.prototype.eval`, `Redis.prototype.script`, `Redis.prototype.pipeline`, `Redis.prototype.multi`, `Redis.prototype.command`, `Redis.prototype.ping`, `Redis.prototype.close`, `RedisScript.prototype.run`, `RedisPipeline.prototype.exec`, `RedisTransaction.prototype.exec`, `RedisError` (FR-001, FR-002)
- [ ] T007 [US1] `std/cache/`: `LruCache`, `LruCache.prototype.get`, `LruCache.prototype.set`, `LruCache.prototype.has`, `LruCache.prototype.delete`, `LruCache.prototype.clear`, `LruCache.prototype.size`, `LruCache.prototype.bytes`, `LruCache.prototype.getOrLoad`, `LruCache.prototype.stats`, `cache.local`, `cache.memo`, `cache.redis`, `RemoteCache.prototype.get` (FR-001, FR-003, FR-004)
- [ ] T008 [US1] `std/cache/`: `RemoteCache.prototype.set`, `RemoteCache.prototype.delete`, `RemoteCache.prototype.getOrLoad` (FR-001, FR-003, FR-004)
- [ ] T009 [US2] `std/nats/` and `crates/rt-std-nats`: `nats.connect`, `NatsClient.prototype.publish`, `NatsClient.prototype.subscribe`, `NatsClient.prototype.request`, `NatsClient.prototype.flush`, `NatsClient.prototype.drain`, `NatsClient.prototype.close`, `NatsClient.prototype.jetstream`, `NatsMessage.prototype.respond`, `NatsMessage.prototype.json`, `JetStream.prototype.publish`, `JetStream.prototype.addStream`, `JetStream.prototype.consumer`, `Consumer.prototype.fetch` (FR-001, FR-005). The protocol, the client, the order of the servers and the logins are written and tested in the crate without a server; the sockets and `std/nats/` are missing
- [ ] T010 [US2] `std/nats/` and `crates/rt-std-nats`: `Consumer.prototype.consume`, `JsMessage.prototype.ack`, `JsMessage.prototype.nak`, `JsMessage.prototype.term`, `JetStream.prototype.kv`, `KvBucket.prototype.get`, `KvBucket.prototype.put`, `KvBucket.prototype.delete`, `KvBucket.prototype.watch` (FR-001, FR-005). The requests, the acknowledgements, the pulls and the buckets are written and tested in the crate; `std/nats/` is missing
- [ ] T011 automatic pipelining per tick in `crates/rt-std-redis/src/pipeline.rs` (FR-002). The pipeline is written and tested without a server; the core that writes it at the end of each tick is missing
- [ ] T012 `crates/rt-std-redis/src/cluster.rs` and `sentinel.rs`: Cluster slot routing and Sentinel discovery (FR-002). The slots, the redirections and the search of a master are written and tested without a server; the connections to the nodes are missing
- [ ] T013 `std/redis/`: metrics and spans of the clients (FR-006)

## Fuzzing (D-054)

- [ ] T014 `fuzz/targets/resp3.rs`, `nats_protocol.rs`, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)
## Phase 3: closing
- [ ] T015 `docs/tracking.md`: throughput and latency measurements (SC-002, SC-003)
- [ ] T016 `docs/tracking.md`: coverage at 95 % (SC-001)

