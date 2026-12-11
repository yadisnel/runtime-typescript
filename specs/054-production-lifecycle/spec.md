# Specification 054: Production life cycle

**Branch**: `054-production-lifecycle` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M4 · **Source**: design document chapter 7 (7.2 to 7.6), figure 4; decisions D-022, D-035, D-036, D-037.

## Summary

This specification fixes what an rt executable does from start to exit. At startup it reads and validates its
configuration (stopping with a clear error if something required is missing), creates one pinned thread per core,
initializes reactor, heap, arenas, database pools and caches on each core, runs migrations on core 0 when configured,
opens the listening sockets, runs the application's `onStart` hooks and only then reports ready on `/_rt/health`. On
`SIGTERM` it reports not ready so the balancer stops sending traffic, stops accepting, drains in-flight requests up to
a configurable time, runs `onStop` hooks, closes connections and exits. Updating is a rolling restart; on one machine
the new process can take the sockets of the old one without closing connections. A serious failure on a core ends the
process with a clear code for the orchestrator to restart it; a request over its time limit is cancelled and its arena
freed.

## User stories

### Story 1: start in milliseconds, ready only when ready (P1)

As someone who deploys behind a balancer, I want `/_rt/health` to answer 200 only after everything is initialized, and startup to take under 50 ms.

Independent test: measure exec to the first 200 of `/_rt/health` for `examples/rest-api` with a local PostgreSQL.

Acceptance scenarios:

1. Given a missing `DATABASE_URL`, when started, then the process exits with 78 and the list of problems before opening sockets.
2. Given a valid configuration, when started, then `/_rt/health` returns 503 until `onStart` hooks finish, then 200.

### Story 2: shutdown without dropped requests (P1)

As someone who deploys to Kubernetes, I want `SIGTERM` to finish in-flight requests before exiting.

Independent test: under load, send `SIGTERM`; every request accepted before the signal completes; the process exits 0 within the drain time.

### Story 3: updates without closing connections on one machine (P2)

As someone who runs rt under systemd on one machine, I want to update the executable with no refused connection.

Independent test: a handover under 1,000 requests per second with zero failures.

### Story 4: failures that are clear (P1)

As someone on call, I want a failing core to stop the process with a code and a message I can act on.

Independent test: fault injection: a runtime panic, out-of-memory outside a request, a stall over the limit.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-lifecycle.md` exists with its behaviour.
- **FR-002**: Startup follows the steps of section 7.3 in order: configuration (039), cores (002), per-core initialization, listeners, `onStart` hooks, readiness; migrations run on core 0 between per-core initialization and listeners when `[database] migrate = true`.
- **FR-003**: Startup of `examples/rest-api` takes under 50 ms from exec to ready (excluding the database round trips of migrations).
- **FR-004**: On the first `SIGTERM` or `SIGINT`: `/_rt/health` returns 503; after `shutdown.delay` (default 0 s, to let balancers notice) every core stops accepting, HTTP/1.1 connections get `Connection: close` on their next response, HTTP/2 connections get `GOAWAY`, WebSockets and SSE streams get a close with 1001 and a final event.
- **FR-005**: In-flight requests drain up to `shutdown.drain` (default 30 s); then remaining requests are cancelled; `onStop` hooks run; pools close; logs and spans flush; exit code 0, or 1 when hooks failed.
- **FR-006**: A second signal exits at once with 130 (002 FR-016).
- **FR-007**: `--handover` takes the listeners of the old process (D-022), which then drains as on `SIGTERM`; `LISTEN_FDS` activation is supported.
- **FR-008**: A request over its time limit (D-035) is cancelled: its `signal` aborts, its task is dropped at the next await or preemption point, its arena is freed, and the client gets 503 if no headers were sent.
- **FR-009**: A panic of the runtime or out-of-memory outside a request ends the process with 101 or 137 after logging the cause and the core; it never keeps serving with fewer cores.
- **FR-010**: Under systemd the executable sends `READY=1` and `STOPPING=1` through `NOTIFY_SOCKET` when present and supports `WatchdogSec` with `WATCHDOG=1` from core 0.
- **FR-011**: A container image built `FROM scratch` with only the executable starts and serves (7.2).
- **FR-012**: Every path of `contracts/reserved-paths.md` has the owner, default state and access of its row;
  an application route under `/_rt/` or `/_a/` is `route::reserved` at compile time.

### Success criteria

- **SC-001**: Startup under 50 ms to ready for `examples/rest-api` (chapter 14).
- **SC-002**: Zero failed requests accepted before `SIGTERM` in the shutdown test, and zero during a handover at 1,000 requests per second.
- **SC-003**: Each injected failure produces its exit code and a log line naming the core and the cause.

## Edge cases

- `SIGTERM` during startup: startup stops at the next step, `onStop` hooks of started cores run, exit 0.
- A hook that never resolves: bounded by `shutdown.drain`.
