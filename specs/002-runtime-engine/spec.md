# Specification 002: Runtime engine

**Branch**: `002-runtime-engine` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**: design
document chapter 5 (5.1, 5.3, 5.5, 5.6), sections 7.3 to 7.5; decisions D-004, D-005, D-021, D-022, D-036.

## Summary

The runtime of rt is the TeselaDB engine, a Rust translation of Seastar that already runs one thread per core with its
own reactor, task queues, timers, allocator and I/O queues (D-005). This specification copies it from commit
`a89358192` of `teseladb` into `crates/rt-engine`, removes what rt does not use, and adds on top, in the new crate
`crates/rt-runtime`, what an rt executable needs: starting one pinned thread per core within the cgroup limits, one
listening socket per core with `SO_REUSEPORT` and CPU steering, socket handover between processes, `sendfile` for
assets, a bounded blocking pool whose results come back to the calling core, signal handling for shutdown and
reload, and the hooks the collector, the arenas and compiled code use. When it closes, the copied test suite passes on
`linux-x64` and `linux-arm64`, with io_uring and with epoll, and every micro-benchmark of the engine is at least as fast
as in TeselaDB on the same machine.

## User stories

### Story 1: the engine copied, registered and green (P1)

As an rt developer, I want the TeselaDB engine inside the workspace with every file registered and its tests passing,
so that rt starts from a measured, fixed runtime.

Why this priority: every runtime piece of rt sits on the engine.

Independent test: `cargo test -p rt-engine` in the Linux image on both targets, and `cargo xtask origin --check`.

Acceptance scenarios:

1. Given the copied crate, when its test suite runs on `linux-x64` with io_uring, with epoll and with linux-aio, then
   every test passes and the count equals the count in TeselaDB at the same commit, minus the tests of removed modules
   listed in the inventory.
2. Given `docs/origin.md`, when `cargo xtask origin --check` runs, then every file of `crates/rt-engine` has its row
   with its state (`kept`, `adapted`, `removed`).

### Story 2: only what rt uses (P1)

As an rt developer, I want the modules rt does not use removed with their tests and no C library linked, so that the
executable stays small and static with musl.

Why this priority: gnutls, c-ares, DPDK and hwloc would make static musl linking impossible.

Independent test: build a program that starts the engine for `x86_64-unknown-linux-musl` and check with `readelf -d`
that it has no dynamic section.

Acceptance scenarios:

1. Given `crates/rt-engine`, when searched for `gnutls`, `ares_`, `rte_`, `hwloc`, `virtio`, `dhcp`, then nothing is
   found.
2. Given a static musl build, when it runs in a `FROM scratch` image, then it starts, serves one TCP echo and exits 0.

### Story 3: one pinned thread per core within the cgroup (P1)

As someone who deploys an rt executable in a container, I want it to start as many cores as the CPUs it may use, pinned
to them, so that it neither oversubscribes a quota nor leaves CPUs idle.

Why this priority: the core count drives every per-core resource.

Independent test: run the executable with `docker run --cpus=2.5 --cpuset-cpus=0-7` and read `/_rt/metrics`.

Acceptance scenarios:

1. Given an affinity mask of 8 CPUs and `cpu.max` of `250000 100000`, when the runtime starts, then it starts 3 cores,
   pinned to the first 3 CPUs of the mask.
2. Given `RT_CORES=2`, when it starts, then it starts 2 cores whatever the mask.
3. Given `server.pin = false`, when it starts, then threads are not pinned and the metric `rt_core_pinned` is 0.

### Story 4: connections spread across cores (P1)

As someone who runs an rt server, I want each core to accept its own connections, so that no core is a bottleneck and
a connection never moves.

Why this priority: it is the thread-per-core model of section 5.1.

Independent test: 64 client connections against 4 cores; each core's connection counter is between 8 and 24.

Acceptance scenarios:

1. Given `server.steer = "cpu"`, when a connection arrives on a NIC queue bound to CPU 2, then core 2 accepts it.
2. Given `server.steer = "hash"`, when 10,000 connections arrive, then no core gets more than 35 % of them.

### Story 5: socket handover and signals (P1)

As someone who updates an rt server on one machine, I want the new process to take the listening sockets of the old
one, and the old one to drain and exit on `SIGTERM`, so that no client sees a refused connection.

Why this priority: `rt dev` (041) and zero-downtime updates (054) both depend on it.

Independent test: a load of 1,000 requests per second during a handover; no request fails.

Acceptance scenarios:

1. Given a running process and a new one started with `--handover <socket>`, when the new one asks for the listeners,
   then it receives every listening descriptor through `SCM_RIGHTS`, starts accepting, and the old one stops accepting.
2. Given systemd socket activation with `LISTEN_FDS=2` and `LISTEN_PID` equal to the process id, when the runtime
   starts, then it uses descriptors 3 and 4 instead of opening its own.
3. Given `SIGTERM`, when it arrives, then the shutdown sequence of 054 starts on every core; a second `SIGTERM` or
   `SIGINT` exits at once with code 130.

### Story 6: blocking work off the cores (P1)

As a library author, I want to run a blocking call on a separate pool and get its result as a future on my core, so
that a core never stops serving requests.

Why this priority: SQLite, image transforms, `blocking` FFI functions and file system calls without io_uring need it.

Independent test: 1,000 blocking calls of 10 ms from 4 cores with a pool of 16 threads; the latency of a concurrent
plaintext load stays within 10 % of its baseline.

Acceptance scenarios:

1. Given `spawn_blocking(f)` on core 1, when `f` returns on a pool thread, then the future completes on core 1.
2. Given a full queue, when `spawn_blocking` is called, then it waits on a per-core semaphore and never grows the queue
   beyond `blocking.queue`.

## Requirements

### Functional requirements

- **FR-001**: `crates/rt-engine` is the copy of `crates/teseladb-engine` of `teseladb` at commit `a89358192`, with its
  `NOTICE`, `LICENSE-APACHE`, tests, benchmarks and examples, the crate renamed to `rt-engine` (library `rt_engine`) and
  every `teseladb` identifier, path and comment renamed.
- **FR-002**: Every file of the copy has a row in `docs/origin.md` with source path, destination path, SHA-256 of the
  source content, state and the requirement of each change.
- **FR-003**: The copy removes these modules with their tests, benchmarks and examples: the native network
  stack (`net/native_stack.rs`, `net/native_stack_impl.rs`, `net/net.rs`, `net/tcp.rs`, `net/tcp_stack.rs`,
  `net/ip.rs`, `net/ip_checksum.rs`, `net/udp.rs`, `net/arp.rs`, `net/dhcp.rs`, `net/ethernet.rs`,
  `net/packet_util.rs`, `net/toeplitz.rs`, `net/proxy.rs`, `net/md5.rs`), the drivers (`net/virtio.rs`,
  `net/virtio_interface.rs`, `net/dpdk.rs`, `net/dpdk_rte.rs`, `core/dpdk_rte.rs`), `rpc/`, `lz4`,
  `core/scollectd*.rs`, `net/tls.rs`, `net/dns.rs`, and the features `tls`, `dns`, `dpdk`, `hwloc`, `tcp_debug` and
  `gnutls_legacy`. The modules that the POSIX stack, the HTTP code and the I/O streams use stay: `net/packet.rs`,
  `net/ipv4_address.rs` and `net/ipv6_address.rs`; the constructors of `Ipv4Addr` move from `net/net.rs` to
  `net/socket_defs.rs`. The WebSocket server stays: its handshake computes SHA-1 and base64 in Rust instead of
  gnutls. The built-in topology replaces hwloc.
- **FR-004**: `rt-engine` has no dependency in `Cargo.toml` and links no C library besides the libc; a static musl build
  has no dynamic section, runs, serves TCP on the POSIX stack and counts the unwinds of its reactors. The engine uses no
  function that only glibc has: with musl, threads pin themselves with `pthread_setaffinity_np`, backtraces walk the
  stack with `_Unwind_Backtrace`, and a panic hook counts unwinds where glibc's `_Unwind_RaiseException` and
  `dl_iterate_phdr` cannot be replaced. The engine replaces the C `malloc` family only with glibc, where the dynamic
  loader finds the libc functions it hides; a static musl executable keeps musl's `malloc` for C callers and for the
  threads that are not cores, and Rust code allocates from the engine through its global allocator.
- **FR-005**: `rt-engine` builds and passes its tests on `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`,
  `aarch64-unknown-linux-gnu` and `aarch64-unknown-linux-musl`, with each reactor backend (`io_uring`, `epoll`,
  `linux-aio`).
- **FR-006**: The `#[global_allocator]` of the engine moves out of the library into the macro
  `rt_runtime::use_engine_allocator!()`, which only executables built by `rt build` invoke; the compiler and the CLI use
  the system allocator.
- **FR-007**: `crates/rt-runtime` provides `Runtime::builder()` with `cores`, `pin`, `memory_per_core`,
  `reactor_backend`, `blocking(threads, queue_per_core)` and `task_quota`, and `Runtime::run(main)` that starts one
  thread per core, runs `main` on each core and returns the exit code when every core has stopped. The engine starts
  with the options the runtime derives from that configuration alone: the program's own arguments and the engine's
  configuration files in `$HOME/.config/engine` never reach it.
- **FR-008**: The default core count is the number of CPUs in the affinity mask (`sched_getaffinity`) capped by the
  cgroup v2 quota (`cpu.max`, `quota / period` rounded up) and the cgroup v1 quota when v2 is absent; `RT_CORES` and
  `Builder::cores` override it; the value is at least 1 and at most the size of the mask.
- **FR-009**: With pinning on (the default), core `k` is pinned with `sched_setaffinity` to the `k`-th CPU of the mask;
  the per-core memory comes from the NUMA node of that CPU when the machine has several nodes.
- **FR-010**: `listen(addr, options)` opens one listening socket per core with `SO_REUSEADDR` and `SO_REUSEPORT`,
  `TCP_NODELAY` on accepted sockets, backlog from `options.backlog` (default 4096) and `IPV6_V6ONLY` off for `[::]`.
- **FR-011**: With `steer = "cpu"` (default), the runtime attaches to the reuseport group a classic BPF program that
  loads `SKF_AD_CPU` and returns the index of the core pinned to that CPU (a table of the cores' CPUs, and the CPU
  modulo the number of cores for a CPU of no core or a group too large for a table), so a connection goes to the socket
  of the core whose CPU received it. The program returns a position in the group, so the cores join the group in their
  order: core `k` waits up to one second for cores `0` to `k - 1`. With `steer = "hash"`, pinning off, cores that did
  not join in order, or a kernel that refuses the program, the runtime attaches nothing and the kernel's hash spreads
  the connections; the runtime logs that once.
- **FR-012**: A connection, its requests and its timers live on the core that accepted it until the connection closes.
- **FR-013**: `handover_listen(path)` serves the listening descriptors of the process over a Unix socket at `path`;
  `handover_take(path)` connects, receives every descriptor with `SCM_RIGHTS` with its address, and replies when it
  accepts; the old process then stops accepting on every core.
- **FR-014**: When `LISTEN_PID` equals the process id and `LISTEN_FDS` is set, the runtime takes the descriptors from 3
  onwards and, when `LISTEN_FDNAMES` is set, matches them to listeners by name.
- **FR-015**: `sendfile(socket, file, offset, length)` sends a file range with `sendfile(2)`, splitting at 2 GiB and
  resuming on `EAGAIN` through the reactor; on io_uring it uses `IORING_OP_SPLICE` through a pipe of the core. It
  returns the bytes sent, fewer than asked when the file ends first, after the bytes already written to the stream.
- **FR-016**: The runtime handles `SIGTERM` and `SIGINT` by starting graceful shutdown on every core, a second one by
  exiting with code 130, `SIGHUP` by calling the application's reload hook, and ignores `SIGPIPE`.
- **FR-017**: `spawn_blocking(f)` runs `f` on the blocking pool (default `max(4, 2 × cores)` threads, queue of `1024`
  per core) and returns a future that completes on the calling core; a panic in `f` comes back as an error, never a
  crash of the core, and a call beyond the core's queue is refused at once with `BlockingError::QueueFull`.
- **FR-018**: The pool threads are not pinned to the cores' CPUs, run with `SCHED_OTHER` and nice 5, and are named
  `rt-blocking-N`; core threads are named `rt-core-N`, except core 0, the process's main thread, which keeps the
  program's name that `ps`, `pidof` and systemd show.
- **FR-019**: The runtime exports for compiled code `need_preempt()`, which reads the per-core preemption flag the
  reactor sets when the task quota (default 500 µs) expires, so compiled loops yield at their back-edges (010).
- **FR-020**: The runtime exposes per-core hooks `on_core_start`, `on_core_stop`, `on_task_end` and `on_idle`, which the
  collector (011) and the request arenas use; `on_task_end` runs when a top-level task started with `spawn` ends, also
  when it is dropped unfinished; `on_idle` runs when the reactor has no ready task before it polls, and again instead of
  sleeping while a hook reports more idle work.
- **FR-021**: The runtime starts with io_uring when `io_uring_setup` succeeds and the kernel is 5.15 or later, and
  falls back to epoll otherwise, logging the backend and the reason once (D-004); `RT_REACTOR=epoll|io_uring|linux-aio`
  forces one.
- **FR-022**: A panic on a core thread prints the panic message and the stack trace and aborts the process with exit
  code 101; it never leaves the process with fewer cores serving.
- **FR-023**: The stall detector of the engine stays on with a threshold of 50 ms by default and logs the stack of a
  task that holds the core longer, with the TypeScript frames resolved by 017.
- **FR-024**: Memory per core defaults to the machine memory minus 10 % reserve divided by the core count, capped by the
  cgroup memory limit (`memory.max`); `server.memory_per_core` overrides it.
- **FR-025**: The engine's HTTP/1.1 server and client, WebSocket server, metrics, Prometheus exposition, log, file
  streams, semaphores, gates, queues, `sharded`, `smp` and `alien` stay public in `rt-engine` for the crates of the
  standard library.

### Success criteria

- **SC-001**: Every micro-benchmark of `rt-engine` (`smp_submit_to_perf`, `allocator_perf`, `coroutine_perf`,
  `future_util_perf`, `fstream_perf`, `container_perf`, `fair_queue_perf`, `http_client_perf`, `syscall_handoff_perf`)
  is at least as fast as the same benchmark of TeselaDB's engine at `a89358192`, on the same machine, three rounds,
  outside the spread.
- **SC-002**: A static musl executable that starts the runtime is under 3 MB stripped and starts its cores and
  listeners in under 10 ms on 16 cores.
- **SC-003**: A plaintext HTTP/1.1 server built directly on `rt-runtime` serves at least 90 % of the requests per second
  of the same server on TeselaDB's engine, with `wrk` on 16 cores.
- **SC-004**: During a handover under 1,000 requests per second, zero requests fail.
- **SC-005**: With 4 cores and 16 blocking threads busy with 10 ms calls, the p99 of a concurrent plaintext load rises
  less than 10 %.

## Edge cases

- `cpu.max` set to `max`: no quota; the mask decides.
- An affinity mask with holes (`0,2,4,6`): cores pin to those CPUs in order.
- `SO_ATTACH_REUSEPORT_CBPF` refused (old kernel or seccomp): the runtime falls back to `"hash"` and logs it once.
- A handover socket path that already exists: removed if no process listens on it; otherwise the start fails with code
  2 and a clear message.
- `sendfile` on a file shorter than the requested length: sends what exists and returns the count.
