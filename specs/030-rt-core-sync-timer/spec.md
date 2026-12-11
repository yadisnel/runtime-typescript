# Specification 030: `rt:core`, `rt:sync` and `rt:timer`

**Branch**: `030-rt-core-sync-timer` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M1 (the Redis and NATS backends of FR-005: M2, with 027 and 037) · **Source**: design document sections 5.4 and 9.4, the `rt:core`, `rt:sync` and `rt:timer` rows of 12.1 and the example of 12.3.

## Summary

`rt:core`, `rt:sync` and `rt:timer` hold the concurrency primitives of rt. `rt:core` gives access to the cores: their list, running
code on another core with `submitTo`, gathering a result from every core, a value per core with `local`, and broadcast
channels that copy a message to every core of the process, or of several machines through Redis or NATS. Everything
that crosses cores is `Sendable` and checked at compile time. `rt:sync` has the primitives for tasks of one core:
channels, semaphores, an async lock, `Notify`, `OnceCell` and `select`. `rt:timer` has sleeping, timeouts, intervals,
debounce, throttle and retries over the core's timer wheel.

## User stories

### Story 1: broadcast to every core (P1)

As a developer of a chat, I want to send a message to the users whose sockets live on any core.

Independent test: the chat example of section 5.4 with 4 cores and 400 WebSocket clients; every client receives every message once.

Acceptance scenarios:

1. Given `for (const c of cores()) await submitTo(c, () => rooms.local().emit(room, msg))`, when run, then each core emits to its own connections.
2. Given a closure that captures a socket in `submitTo`, when compiled, then the diagnostic is `core::not-sendable` naming the captured variable.

### Story 2: bounded work inside a core (P1)

As a developer, I want a semaphore and timeouts to bound outgoing calls.

Independent test: a load test where a semaphore of 10 limits concurrent upstream calls per core.

### Story 3: several machines (P2)

As someone who runs three processes, I want a broadcast channel backed by NATS or Redis to reach every process.

Independent test: three processes with a NATS backend; a message published by one reaches the 12 cores of the three.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of the three contracts exists with its behaviour.
- **FR-002**: `submitTo` and `mapCores` run on the engine's `smp` queues (002) with no lock on the cores; captured values and results are copied or moved, never shared.
- **FR-003**: `Sendable` is checked at compile time; a non-sendable capture or result is `core::not-sendable` with the offending variable and its type.
- **FR-004**: `local(init)` creates one value per core lazily; its value is per-core heap data (011).
- **FR-005**: Broadcast channels copy each message once per core through the `smp` queues; with a Redis or NATS backend, messages are serialized with the generated MessagePack codec of their type (027) and received by every process.
- **FR-006**: `rt:sync` primitives work only within one core and need no atomics; an attempt to use one from another core through a capture is `core::not-sendable`.
- **FR-007**: `rt:timer` functions use the engine's per-core timer wheel; cancellation through `AbortSignal` frees the timer at once.
- **FR-008**: `retry` applies the backoff of the contract and stops on `signal` or when `retryIf` returns false.

### Success criteria

- **SC-001**: Every symbol has tests on one and on many cores.
- **SC-002**: A `submitTo` round trip between two cores under 2 µs on x86_64 at 3 GHz.
- **SC-003**: A broadcast to 16 cores under 10 µs; across three processes with NATS under 1 ms on a local network.

## Edge cases

- `submitTo` to the current core: runs as a microtask, no copy.
- A core that stops during `submitTo` (shutdown): the promise rejects with `ERR_CORE_STOPPED`.
