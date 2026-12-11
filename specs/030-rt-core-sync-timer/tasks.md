# Tasks: 030 `rt:core`, `rt:sync` and `rt:timer`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/core/tests/`: multi-core tests of `submitTo`, `mapCores`, `local`, channels; `core::not-sendable` programs; fail first (FR-002, FR-003)
- [ ] T002 [US2] `std/sync/tests/` and `std/timer/tests/` with a controllable clock; fail first (FR-006, FR-007)

## Phase 2: the modules
- [ ] T003 [US1] `std/core/`: `cores`, `coreId`, `coreCount`, `submitTo`, `mapCores`, `local`, `channel`, `BroadcastChannel`, `BroadcastChannel.prototype.publish`, `BroadcastChannel.prototype.subscribe`, `BroadcastChannel.prototype.messages`, `BroadcastChannel.prototype.close`, `Subscription.prototype.unsubscribe`, `Sendable` (FR-001, FR-002, FR-003, FR-004, FR-005)
- [ ] T004 [US2] `std/sync/`: `Channel`, `Channel.prototype.send`, `Channel.prototype.trySend`, `Channel.prototype.recv`, `Channel.prototype.tryRecv`, `Channel.prototype.close`, `Channel.prototype.closed`, `Channel.prototype.length`, `Channel.prototype.[Symbol.asyncIterator]`, `Semaphore`, `Semaphore.prototype.acquire`, `Semaphore.prototype.tryAcquire`, `Semaphore.prototype.available`, `Semaphore.prototype.withPermit` (FR-001, FR-006)
- [ ] T005 [US2] `std/sync/`: `Permit.prototype.release`, `AsyncLock`, `AsyncLock.prototype.lock`, `AsyncLock.prototype.tryLock`, `AsyncLock.prototype.withLock`, `AsyncLock.prototype.locked`, `Notify`, `Notify.prototype.notifyOne`, `Notify.prototype.notifyAll`, `Notify.prototype.wait`, `OnceCell`, `OnceCell.prototype.get`, `OnceCell.prototype.getOrInit`, `OnceCell.prototype.set` (FR-001, FR-006)
- [ ] T006 [US2] `std/sync/`: `select` (FR-001, FR-006)
- [ ] T007 [US2] `std/timer/`: `sleep`, `timeout`, `withTimeout`, `interval`, `debounce`, `throttle`, `retry`, `deadline`, `TimeoutError` (FR-001, FR-007, FR-008)
- [ ] T008 `crates/rtc-types/src/sendable.rs`: the compile-time check (FR-003)
- [ ] T009 `crates/rt-std-core/src/smp.rs`: copies and moves through the engine queues (FR-002)
- [ ] T010 [US3] M2, after 027 and 037: Redis and NATS backends of `channel` with three-process tests (FR-005)

## Phase 3: closing
- [ ] T011 latency measurements of `submitTo` and broadcasts (SC-002, SC-003)
- [ ] T012 coverage of `rt:core`, `rt:sync` and `rt:timer` at 95 % (SC-001)
