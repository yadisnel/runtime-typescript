# Tasks: 011 Memory, collector and arenas

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: M0, arenas and the heap (story 1, P1)

- [x] T001 [US1] `crates/rt-gc/tests/arena.rs`: bump allocation, dedicated blocks, release on end, on cancellation, on exception; fail first (FR-008, FR-009)
- [x] T002 [US1] `crates/rt-gc/src/arena.rs`: `Arena::enter`, `Arena::alloc`, `Arena::contains`, `Arena::id_of`, `Arena::resume`, release with the task through `Arena::run` (FR-008, FR-009)
- [x] T003 [US1] `crates/rt-gc/src/space.rs`, `run.rs`, `size_class.rs`, `large.rs` with `Heap::init_core`, `Heap::drop_core` and `Heap::alloc` from the engine allocator (FR-001, FR-002, FR-003)
- [x] T004 [US1] `crates/rt-gc/src/type_info.rs`: `TypeInfo::register` and `TypeInfo::register_table` from compiler tables (FR-004)
- [x] T005 [US1] `crates/rt-gc/src/type_info.rs`: read-only data with immortal headers, never scanned (FR-010)
- [ ] T006 [US1] `docs/tracking.md`: arena release benchmark (SC-004)

## Phase 2: M1, mark and sweep (story 2, P1)

- [x] T007 [US2] `crates/rt-gc/tests/model.rs`: random sequences of allocations, stores, root changes and collections against a reference model; fail first (FR-004)
- [x] T008 [US2] `roots.rs` and `conservative.rs`: task stacks, module bindings, queues, state structs, native roots through `Heap::root`, `Heap::set_stack` and `Heap::add_root_source`, `Roots::program` (FR-004)
- [x] T009 [US2] `mark.rs` (incremental) and the lazy sweep of `run.rs` and `space.rs` with `Heap::collect` and `Heap::idle_work` (FR-005)
- [ ] T010 [US2] collection triggers and `use_collector` in `crates/rt-runtime/src/memory.rs`, which wires `on_core_start`, `on_task_end` and `on_idle` (FR-006)
- [x] T011 [US2] `finalize.rs`: `Heap::register_finalizer`, `Heap::run_finalizers` and finalizers run on the core (FR-011)
- [ ] T012 [US2] out-of-memory path: `ERR_OUT_OF_MEMORY`, 503, abort with 137 outside requests (FR-012)
- [x] T013 [US2] `verify.rs` and stress mode (FR-014, FR-015)
- [x] T014 [US2] `stats.rs` and `Heap::stats` with the metrics of FR-013 (FR-013)
- [ ] T015 [US2] `docs/tracking.md`: whole suite under stress and verify (SC-003)
- [ ] T016 [US2] collector share on `examples/rest-api` under load (SC-002)

## Phase 3: M4, generations (story 3, P2)

- [x] T017 [US3] `crates/rt-gc/tests/generations.rs`: minor collections keep old objects, card marking finds old-to-young pointers; fail first (FR-007)
- [x] T018 [US3] `generations.rs` and `cards.rs`, barrier wired to `rt_write_barrier` (FR-007)
- [ ] T019 [US3] pause benchmarks with 1 and 4 GiB of live cache, M1 and M4 compared, and the marking of a heap of arrays before and after the type ids of D-072 (commit `2fba984a`), which has not been measured; results in `docs/tracking.md` (SC-001)

## Security review (D-054)

- [ ] T020 release-build abort test with a deliberately wrong escape annotation, then the `arena check in release`: the range check in `rt_write_barrier` in both builds, and its cost measured (FR-016, SC-005)

## Phase 4: closing

- [ ] T021 Miri on size classes and arenas; coverage of `rt-gc` at 95 % (SC-003)

## Phase 5: weak references of 019

- [x] T022 [US2] `crates/rt-gc/tests/weak.rs` and `crates/rt-gc/tests/model.rs` first, then `crates/rt-gc/src/weak.rs`: `Heap::weak_cell`, `Heap::take_notices`, `Heap::keep_for_job`, `Heap::end_job` (FR-011)

## Phase 6: small arenas (story 1, P1)

- [x] T023 [US1] `crates/rt-gc/tests/arena.rs` and `arena_memory.rs`: an arena starts with 1 KiB, its blocks grow to 64 KiB, an object skips the sizes where it does not fit, and the memory of 50,000 arenas; fail first (FR-008, SC-006)
- [x] T024 [US1] `crates/rt-gc/src/arena.rs` and `pool.rs`: a free list for each size of block; `crates/rt-gc/examples/arenas.rs`, the cost of an allocation and of an arena before and after (FR-008, SC-004, SC-006)

## Phase 7: figures from outside (story 1, P1)

- [ ] T025 [US1] `crates/rt-gc/tests/collect.rs` and `e2e/tests/m0_hello.rs` first, then `crates/rt-gc/src/stats.rs` and `crates/rt-runtime/src/start.rs`: the bytes taken since the start and `RT_GC_STATS` (FR-013, FR-017)
