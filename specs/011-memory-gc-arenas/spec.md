# Specification 011: Memory, collector and arenas

**Branch**: `011-memory-gc-arenas` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 (arenas), M1
(mark-sweep), M4 (generations) · **Source**: security review of 11-12-2026 (D-054); design document section 5.2, figure 3, risk "GC complexity" of 15.1;
decisions D-005, D-019.

## Summary

Memory is managed at two levels, per core. Values that do not outlive a request go to the request's arena, a chain of
blocks freed at once when the response ends, without walking it. Values that survive go to the core's heap, managed by
a collector that only that core's thread touches, so it needs no synchronization and no global pause. The first
collector (M1) is a non-moving mark and sweep with size classes, conservative roots on the stacks of the core's tasks
and precise tracing of heap objects. The second (M4) adds generations with sticky mark bits and card marking. Both get
their memory from the engine's per-core allocator. Read-only memory (literals, `comptime` constants, assets) is never
collected and is shared by every core.

## User stories

### Story 1: requests that never touch the collector (P1)

As someone who runs an rt server, I want the memory of a request freed at once when it ends, so that a request costs
no collection work.

Independent test: the `rest-api` example under constant load for 10 minutes; collector time per second of serving
stays under 1 % and resident memory is flat.

Acceptance scenarios:

1. Given a request whose allocations are all `arena`, when the response finishes, then its arena blocks return to the
   core's free list in O(number of blocks), with no per-object work.
2. Given a request that times out, when it is cancelled, then its arena is freed the same way.

### Story 2: short, local pauses (P1)

As someone who runs an rt server with in-memory caches, I want collections to pause only their own core, briefly, so
that the p99 latency stays flat.

Independent test: a cache of 1 GiB across 8 cores under load; the p99.9 of request latency is within 1 ms of the same
load with no cache.

Acceptance scenarios:

1. Given a core whose heap reaches its threshold, when it collects, then only that core pauses, and the pause is under
   the budget of `contracts/gc-parameters.md` for its heap size.
2. Given an idle core, when the reactor has no ready task, then it does incremental marking or sweeping in the
   `on_idle` hook (002) instead of waiting for the threshold.

### Story 3: the young generation (P2)

As someone who runs an rt server with long-lived state, I want short-lived heap objects collected without tracing the
old ones, so that pauses do not grow with the cache size.

Independent test: same as story 2 with a 4 GiB cache; minor collections take under 1 ms.

## Requirements

### Functional requirements

- **FR-001**: Each core has one heap, owned by its thread; no other thread reads or writes it. Objects move between
  cores only as copies or moves through `rt:core` (030).
- **FR-002**: The heap obtains memory from the engine's per-core allocator in 1 MiB segments from the core's NUMA node,
  within `server.memory_per_core` (002).
- **FR-003**: Small objects (up to 8 KiB) are allocated from size-class pages (16-byte steps up to 128 bytes, then 12.5 %
  steps); large objects get their own page run; allocation is a bump or free-list pop with no locks.
- **FR-004**: The M1 collector is non-moving mark and sweep: roots are the stacks of every task of the core (scanned
  conservatively: any word that points into an allocated object of the heap marks it, interior pointers included), the
  module bindings of the core, the core's microtask and timer queues, the state structs of suspended async functions
  (traced as heap objects) and the handles held by native code; heap objects are traced with the
  pointer maps of their type ids.
- **FR-005**: Marking is incremental with a time slice of 1 ms on idle and runs to completion on allocation pressure;
  sweeping is lazy, page by page, on allocation.
- **FR-006**: A collection starts when allocated bytes since the last one exceed `max(8 MiB, live_bytes ×
  heap_growth)` with `heap_growth` 1.0 by default, or on idle when the heap has grown 50 % since the last collection.
- **FR-007**: The M4 collector adds generations with sticky mark bits: a minor collection marks from the roots and from
  dirty cards only, and leaves old objects marked; the write barrier `rt_write_barrier` (010) marks a 512-byte card
  dirty when an old object gets a pointer to a young one; a major collection clears the marks.
- **FR-008**: Each request and each server task gets an arena: a chain of 64 KiB blocks from a per-core free list,
  bump allocation, objects over 16 KiB in dedicated blocks; the arena is released by `on_task_end` (002) when its task
  ends, including when the task ends by cancellation or by an exception.
- **FR-009**: Arena objects are never traced by the collector, except that the stack scan of a running task that
  points into its own arena does not mark anything (arena pointers are recognized by address range and ignored).
- **FR-010**: Read-only data (string literals, `as const` values, `comptime` results, assets) lives in the executable's
  read-only segments with immortal headers and is never scanned or freed.
- **FR-011**: Finalization is limited to native resources: a heap object holding a native handle (socket, file, SQLite
  statement) registers a finalizer that runs on its core after the sweep finds it dead; `FinalizationRegistry` and
  `WeakRef` of the language core (019) use the same mechanism.
- **FR-012**: When a core cannot allocate within its memory limit after a full collection, it throws `RangeError`
  `ERR_OUT_OF_MEMORY` in the allocating task if that task is a request (the request fails with 503), and aborts the
  process with exit code 137 and a log line otherwise (054).
- **FR-013**: The collector publishes per-core metrics: heap bytes, live bytes after the last collection, collections
  (minor, major), pause time histogram, arena bytes per request histogram, arenas in use (053).
- **FR-014**: `RT_GC_VERIFY=1` makes every collection verify the heap (every pointer from a live object points to a live
  object; no heap object points into an arena) and abort with the offending object on failure.
- **FR-015**: `RT_GC_STRESS=1` collects at every allocation in development builds, for tests.
- **FR-016**: Release builds keep the arena check of 008 FR-006 in the write barrier: every store of a pointer into a heap object compares the stored address with the core's arena ranges, one comparison against two bounds, and aborts with `rt: arena pointer stored in heap` and both allocation sites when it hits; a soundness defect of escape analysis becomes a crash with its cause, never a use-after-free.

### Success criteria

- **SC-001**: With 4 GiB of live cache, a minor collection takes under 1 ms and a major collection's pauses under 5 ms
  each (incremental), on x86_64 at 3 GHz.
- **SC-002**: The `rest-api` example spends under 1 % of core time in the collector under a constant load after warm-up.
- **SC-003**: The whole test suite passes with `RT_GC_STRESS=1` and `RT_GC_VERIFY=1`.
- **SC-004**: Arena release costs under 100 ns per arena block.
- **SC-005**: The release-build check costs under 2 % on the `rest-api` and `fullstack` scenarios, and the deliberate wrong-annotation test aborts in release builds too.

## Edge cases

- A conservative root that looks like a pointer into a freed page: ignored, since the page is not allocated.
- A large object kept alive by a stale integer that looks like a pointer: possible with conservative scanning; bounded
  to objects referenced by exact addresses or interior pointers, and measured by the verifier's statistics.
- A request that lives for hours (a stream): its arena grows; streams allocate per message in a per-message arena
  (035, 044) so the stream's own arena holds only its state.
