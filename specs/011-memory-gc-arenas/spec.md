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
- **FR-004**: The M1 collector is non-moving mark and sweep. Its roots are the stack in use and the stacks of the parked
  tasks of the core (scanned conservatively: any word that points into an allocated object of the heap marks it,
  interior pointers included), the arenas in use (scanned the same way, FR-009), the module bindings of the core, the
  core's microtask and timer queues, the errors in flight and the handles held by native code. The state structs of
  suspended async functions are heap or arena objects that those queues and the promises point to. Heap objects are
  traced with the pointer maps of their type ids.
- **FR-005**: Marking is incremental with a time slice of 1 ms on idle and runs to completion on allocation pressure.
  While a mark is under way, `rt_write_barrier` marks every pointer the program stores in a heap object, and the mark
  ends by reading the roots again without interruption. Sweeping is lazy, page by page, on allocation.
- **FR-006**: A collection starts when allocated bytes since the last one exceed `max(8 MiB, live_bytes ×
  heap_growth)` with `heap_growth` 1.0 by default, or on idle when they exceed half of `max(8 MiB, live_bytes)`. With
  generations (FR-007) a minor collection starts every 8 MiB, and it is a major one when the live bytes reached what
  this formula allowed after the last major one.
- **FR-007**: The M4 collector adds generations with sticky mark bits: an object that survives a collection is old, and the
  bit that says so is its mark for every minor collection. A minor collection marks from the roots and from dirty cards
  only, takes old objects as alive and sweeps only the pages allocated in since the last one; the write barrier
  `rt_write_barrier` (010) marks a 512-byte card dirty when an old object gets a pointer to a young one; a major
  collection does not look at that bit.
- **FR-008**: Each request and each server task gets an arena: a chain of blocks from per-core free lists, bump
  allocation, objects over 16 KiB in dedicated blocks. Each block starts with 16 bytes that link it to the one before. The
  first block has room for 1 KiB of objects, and the next ones have 512 bytes, 2 KiB, 8 KiB and from then on 64 KiB
  (D-081). An object that does not fit in the block whose turn it is takes the first size where it fits.
  When the core has no memory for more blocks of a size, the arena takes a free one of another size where the object fits.
  An arena without objects has no block. The arena belongs to the future of its task (`Arena::run`),
  which makes it the current one each time the task runs, because the tasks of a core run by turns, and releases it when
  the task ends, also when it ends by cancellation or by an exception, after the values of the task are dropped.
- **FR-009**: Arena objects are never marked, moved nor freed one by one, and a pointer to one marks nothing. The arenas in
  use are roots: an arena object can hold the only pointer to a heap object (a value a request took from a cache that
  dropped it since), so a collection reads their blocks conservatively, up to the last allocated byte.
- **FR-010**: Read-only data (string literals, `as const` values, `comptime` results, assets) lives in the executable's
  read-only segments with immortal headers and is never scanned or freed.
- **FR-011**: Finalization is limited to native resources: a heap object holding a native handle (socket, file, SQLite
  statement) registers a finalizer that runs on its core, once, after a mark finds the object dead; the object and what it
  points to stay readable until then and are freed by the next collection. Finalizers run at the end of a task, on idle
  and after an explicit collection, never inside an allocation. `WeakMap`, `WeakSet`, `WeakRef` and `FinalizationRegistry`
  of the language core (019) use weak cells: objects with a key that they do not keep alive and a value that lives while
  the key and the cell do. At the end of a mark, reading a key settles the cells that wait for it, so the work grows with
  the number of cells whatever the order of their keys is. The cells whose key is dead are emptied before the finalizers
  bring any object back.
- **FR-012**: When a core cannot allocate within its memory limit after a full collection, it throws `RangeError`
  `ERR_OUT_OF_MEMORY` in the allocating task if that task is a request (the request fails with 503), and aborts the
  process with exit code 137 and a log line otherwise (054).
- **FR-013**: The collector publishes per-core metrics: heap bytes, live bytes after the last collection, collections
  (minor, major), pause time histogram, arena bytes per request histogram, arenas in use (053).
- **FR-014**: `RT_GC_VERIFY=1` makes every collection verify the heap (every pointer from a live object points to a live
  object; no heap object points into an arena) and abort with the offending object on failure.
- **FR-015**: `RT_GC_STRESS=1` collects at every allocation in development builds, for tests.
- **FR-016**: Release builds keep the arena check of 008 FR-006 in the write barrier: every store of a pointer into a heap
  object compares the stored address with the range of the core's arenas, one comparison against two bounds. Heap segments
  can lie inside that range, so a hit is confirmed with the region in the header of the stored object. The process ends with
  `rt: arena pointer stored in heap` and the types of both objects; a soundness defect of escape analysis becomes a crash
  with its cause, never a use-after-free.
- **FR-017**: `RT_GC_STATS=1` makes an executable write, when each core ends, one line with the figures of its heap:
  `rt-gc: core=0 allocated_bytes=… heap_bytes=… live_bytes=… minor=… major=…`. It goes to the standard error.

### Success criteria

- **SC-001**: With 4 GiB of live cache, a minor collection takes under 1 ms and a major collection's pauses under 5 ms
  each (incremental), on x86_64 at 3 GHz.
- **SC-002**: The `rest-api` example spends under 1 % of core time in the collector under a constant load after warm-up.
- **SC-003**: The whole test suite passes with `RT_GC_STRESS=1` and `RT_GC_VERIFY=1`.
- **SC-004**: Arena release costs under 100 ns per arena block.
- **SC-005**: The release-build check costs under 2 % on the `rest-api` and `fullstack` scenarios, and the deliberate wrong-annotation test aborts in release builds too.
- **SC-006**: An arena whose objects take up to 1 KiB costs the core under 1.5 KiB, its own record included.

## Edge cases

- A conservative root that looks like a pointer into a freed page: ignored, since the page is not allocated.
- A large object kept alive by a stale integer that looks like a pointer: possible with conservative scanning; bounded
  to objects referenced by exact addresses or interior pointers, and measured by the verifier's statistics.
- A request that lives for hours (a stream): its arena grows; streams allocate per message in a per-message arena
  (035, 044) so the stream's own arena holds only its state.
- An array of an outer arena that grows while an inner one is current: its new buffer goes to the heap, because the inner
  arena ends first; the scan of the outer arena keeps it alive.
