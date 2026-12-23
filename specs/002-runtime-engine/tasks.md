# Tasks: 002 Runtime engine

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/](./contracts/).

Paths are paths of this repository. The copied suite must be green before any change; each new behaviour gets its
failing test first.

## Phase 1: story 1, the copy (P1)

- [x] T001 [US1] `crates/rt-engine/`: copy `../teseladb/teseladb/crates/teseladb-engine` at commit `a89358192` with `NOTICE`, `LICENSE-APACHE`, tests, benches and examples (FR-001)
- [ ] T002 [US1] rename the crate to `rt-engine`, library `rt_engine`, and every `teseladb` identifier, path and comment; `cargo test -p rt-engine` green on `linux-x64` with the three backends (FR-001, FR-005)
- [x] T003 [US1] `crates/xtask/src/origin.rs`: engine inventory with SHA-256 per file and state; `docs/origin.md` regenerated and checked (FR-002)
- [x] T004 [US1] record the test count per program next to TeselaDB's count in `docs/tracking.md` (FR-001)

## Phase 2: story 2, removals (P1)

- [x] T005 [US2] `crates/rt-engine/tests/no_c_libraries.rs`: search test for `gnutls`, `ares_`, `rte_`, `hwloc`, `virtio`, `dhcp` in the sources; fails before T006 (FR-003)
- [x] T006 [US2] remove the native stack, DPDK, virtio, ARP, DHCP, `rpc/`, `lz4/`, `scollectd`, `net/tls.rs`, `net/dns.rs` and the features of FR-003 with their tests; suite green after each removal; inventory states updated (FR-003, FR-002)
- [x] T007 [US2] `crates/rt-engine/tests/static_musl.rs`: build `hello_world`, an echo server and an unwind counter for the musl target of the host; check with the test's own ELF reader (no crate, D-046) that they have no `PT_DYNAMIC` or `PT_INTERP` header, so they need neither a loader nor a libc on the machine; run them: the reactors start, the echo server returns the bytes it gets, one caught panic counts one unwind (FR-004)
- [ ] T008 [US2] suite green on the four Rust targets and three backends, arm64 under `qemu-aarch64` (FR-005)

## Phase 3: story 3, cores (P1)

- [x] T009 [US3] `crates/rt-runtime/tests/cores.rs`: fixtures of affinity masks and `cpu.max` files (`max`, `250000 100000`, holes in the mask), `RT_CORES`, pinning off, and of `memory.max` and `/proc/meminfo` for the memory per core with its override; fail first (FR-008, FR-009, FR-024)
- [x] T010 [US3] `crates/rt-runtime/src/cores.rs`: mask, cgroup v2 and v1 quotas, rounding, pinning, NUMA node per core, metric `rt_core_pinned`, memory per core from `memory.max` (FR-008, FR-009, FR-024)
- [x] T011 [US3] `crates/rt-runtime/tests/builder.rs` then `src/lib.rs`: `Runtime::builder`, `Builder::cores`, `Builder::pin`, `Builder::memory_per_core`, `Builder::reactor_backend`, `Builder::blocking`, `Builder::task_quota`, `Builder::build`, `Runtime::run`, `core_id`, `core_count` (FR-007, FR-024)
- [x] T012 [US3] move the global allocator into `use_engine_allocator`; test that a binary without the macro uses the system allocator (FR-006)
- [x] T013 [P] [US3] `crates/rt-runtime/tests/backend.rs` then `src/backend.rs`: io_uring probe, epoll fallback with one log line, `RT_REACTOR` (FR-021)
- [x] T014 [P] [US3] `crates/rt-runtime/tests/panic.rs` then panic hook: message, stack, abort with 101 (FR-022)
- [x] T015 [P] [US3] stall detector threshold and log format test, wired to `server.stall_threshold` through `Builder::stall_threshold` (FR-023)

## Phase 4: story 4, listeners (P1)

- [x] T016 [US4] `crates/rt-runtime/tests/listen.rs`: one socket per core, options, dual stack, accepted socket stays on its core; fail first (FR-010, FR-012)
- [x] T017 [US4] `crates/rt-runtime/src/listen.rs`: `listen`, `ListenOptions`, `Listener::accept`, `TcpStream::read`, `TcpStream::write_all`, `TcpStream::nodelay`, `TcpStream::close` (FR-010, FR-012)
- [x] T018 [US4] `crates/rt-runtime/tests/steer.rs`: CBPF program checked with a simulated `SKF_AD_CPU`, distribution test with 10,000 connections for `hash`, fallback when refused (FR-011)
- [x] T019 [US4] CBPF attach in `src/listen.rs` (FR-011)

## Phase 5: story 5, handover and signals (P1)

- [x] T020 [US5] `crates/rt-runtime/tests/handover.rs`: two processes, descriptors with names, old stops accepting, stale socket path, busy path; fail first (FR-013)
- [x] T021 [US5] `crates/rt-runtime/src/handover.rs`: `handover_listen`, `handover_take` (FR-013)
- [x] T022 [US5] `crates/rt-runtime/tests/socket_activation.rs` then `LISTEN_FDS`, `LISTEN_PID`, `LISTEN_FDNAMES` (FR-014)
- [x] T023 [US5] `crates/rt-runtime/tests/signals.rs` then `src/signals.rs`: `signals::on_shutdown`, `signals::on_reload`, second signal exits 130, `SIGPIPE` ignored (FR-016)
- [x] T024 [US5] handover under load in `crates/rt-runtime/tests/handover_load.rs`: 1,000 requests per second, zero failures (SC-004)

## Phase 6: story 6, blocking pool and hooks (P1)

- [x] T025 [US6] `crates/rt-runtime/tests/blocking.rs`: result on the calling core, panic as error, bounded queue, thread names, nice value; fail first (FR-017, FR-018)
- [x] T026 [US6] `crates/rt-runtime/src/blocking.rs`: `spawn_blocking` and `BlockingError` on the engine thread pool and alien queues (FR-017, FR-018)
- [x] T027 [P] [US6] `crates/rt-runtime/tests/hooks.rs` then `src/hooks.rs`: `on_core_start`, `on_core_stop`, `on_task_end` with `spawn`, `on_idle` order and counts (FR-020)
- [x] T028 [P] [US6] `crates/rt-runtime/tests/preempt.rs` then `need_preempt` and the engine's symbol `rt_need_preempt` (D-057), flag raised after the quota (FR-019)
- [x] T029 [P] [US6] `crates/rt-runtime/tests/sendfile.rs` then `src/sendfile.rs`: `sendfile` over epoll and io_uring splice, files over 2 GiB, short files (FR-015)
- [x] T030 [US6] `submit_to` test across 16 cores and implementation over `smp` (FR-007)
- [x] T031 [US6] `crates/rt-runtime/tests/engine_modules.rs`: the HTTP, WebSocket, metrics, Prometheus, log, fstream, semaphore, gate, queue, `sharded`, `smp` and `alien` modules stay public in `rt-engine`, one compile test per module (FR-025)

## Phase 7: measurements

- [ ] T032 `crates/xtask/src/engine_compare.rs`: builds both engines, runs the nine micro-benchmarks three rounds each, prints both results with spread, fails when rt is slower outside the spread (SC-001)
- [ ] T033 `crates/rt-runtime/examples/plaintext.rs` and the `bench/` scenario `engine-plaintext`, compared with the same server on TeselaDB's engine (SC-003)
- [ ] T034 `docs/tracking.md`: size and startup measurement of the static echo program on 16 cores (SC-002)
- [ ] T035 `docs/tracking.md`: blocking interference measurement with 16 threads of 10 ms calls (SC-005)
- [ ] T036 coverage of `rt-runtime` and of the changed files of `rt-engine` at 95 %; results in `docs/tracking.md` (SC-001)

## Phase 8: connections with limits (story 4, P1)

- [ ] T037 [US4] `crates/rt-runtime/tests/listen.rs` first, then `crates/rt-runtime/src/listen.rs` and `alarm.rs`: `TcpStream::split`, `Reader::read`, `Writer::write_all`, `Stopper::stop_reading`, `Stopper::stop_writing`, `Alarm::set`, `Alarm::poll_rung` (FR-012)
