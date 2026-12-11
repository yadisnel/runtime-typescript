# Implementation plan: 002 Runtime engine

**Branch**: `002-runtime-engine` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Copy, rename and register first, with the copied tests green before any change. Then remove the unused modules one by
one, each removal leaving the suite green. Then build `rt-runtime` on top with tests first. The engine keeps its
internal structure; rt's additions live in `rt-runtime` unless they need engine internals (CPU steering, `sendfile`,
the preemption flag export), which go into the engine with their tests.

## Technical context

- Language: Rust 1.98.0, edition 2024; `unsafe` allowed in `rt-engine` and `rt-runtime` with `// SAFETY:` comments.
- Dependencies: none in `rt-engine`; `rt-runtime` depends on `rt-engine` and `rt-names` only.
- Testing: the copied suite (programs with their own `main` under `tests/entry/`), new tests in `rt-runtime/tests/`,
  Miri on modules without FFI, benchmarks in `benches/`.
- Platform: Linux 5.15+, x86_64 and aarch64, glibc and musl.
- Reference: TeselaDB's engine at `a89358192`, built from `../teseladb/teseladb` for the comparisons of SC-001 and
  SC-003.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | n/a | |
| II. One core, one world | Complies | Per-core reactor, memory, listeners; messages between cores; blocking pool off the cores |
| III. One compiler | n/a | |
| IV. Linux on x86_64 and arm64 | Complies | Four Rust targets, three backends |
| V. Batteries included | n/a | |
| VI. Secure by default | Complies | No C libraries; `SIGPIPE` ignored; abort on core panic |
| VII. Verification first | Complies | Copied suite green before changes; new tests first |
| VIII. Measured performance | Complies | SC-001 and SC-003 against the source engine |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rt-engine/      copy of teseladb-engine (src/engine/{core,coroutine,http,json,net,testing,util,websocket})
crates/rt-runtime/
  src/lib.rs           Builder, Runtime, use_engine_allocator!
  src/cores.rs         affinity, cgroup quota, pinning, NUMA
  src/listen.rs        per-core listeners, CBPF steering
  src/handover.rs      SCM_RIGHTS server and client, LISTEN_FDS
  src/signals.rs       SIGTERM, SIGINT, SIGHUP, SIGPIPE
  src/blocking.rs      blocking pool
  src/hooks.rs         on_core_start, on_core_stop, on_task_end, on_idle
  src/sendfile.rs
  tests/  benches/
```

## Performance budget

- Micro-benchmarks: no worse than the source engine (SC-001).
- Startup of cores and listeners: under 10 ms on 16 cores (SC-002).
- Plaintext: at least 90 % of the source engine (SC-003).
- Blocking pool interference: p99 within 10 % (SC-005).

## Complexity tracking

None.
