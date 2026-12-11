# Research: 002 Runtime engine

## R1. Copy rather than depend

- Decision: copy the crate at a pinned commit (D-005).
- Reason: rt has to change the engine (allocator placement, steering, `sendfile`, hooks, removals) without asking
  TeselaDB to follow; TeselaDB's own rule forbids changing its engine without a measured case.
- Alternatives: a path dependency on `../teseladb` (couples the repositories); a fork with a shared history (the owner
  asked for one repository).

## R2. CPU steering

- Decision: classic BPF with `SO_ATTACH_REUSEPORT_CBPF` returning `SKF_AD_CPU % n`.
- Reason: it keeps a connection on the CPU whose softirq received it, which with RSS gives cache locality; it needs no
  eBPF privileges.
- Alternatives: `SO_INCOMING_CPU` on each socket (only a hint, ignored once the group has more sockets than CPUs);
  eBPF `SK_REUSEPORT` (needs `CAP_BPF`).

## R3. Core count in containers

- Decision: affinity mask capped by the cgroup quota, rounded up (D-036).
- Reason: Kubernetes sets `cpu.max` from limits; running more cores than the quota makes the cores throttle in turns.
  Rounding up uses a fractional quota fully.

## R4. Blocking pool

- Decision: build on the engine's `thread_pool.rs` and `alien.rs`: the pool thread posts the result to the calling
  core's alien queue, which the reactor polls.
- Reason: no locks on the core side; the engine already measures this path in `syscall_handoff_perf`.

## R5. `sendfile` with io_uring

- Decision: `IORING_OP_SPLICE` file to pipe and pipe to socket, with one pipe per core; `sendfile(2)` with epoll.
- Reason: io_uring has no `sendfile` opcode; splice keeps the copy in the kernel.
