# Tasks: 008 Analysis

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: shapes and monomorphization (story 2, P1, M0)

- [x] T001 [US2] `crates/rtc-analysis/tests/shapes.rs`: field order, inheritance, presence bitmaps, shared shape ids; fail first (FR-001)
- [x] T002 [US2] `crates/rtc-analysis/src/reach.rs` and `shapes.rs` (FR-001, FR-010)
- [x] T003 [US2] `crates/rtc-analysis/tests/mono.rs`: instantiation sets, depth limit, merging of identical instantiations (FR-007)
- [x] T004 [US2] `crates/rtc-analysis/src/mono.rs` and `inspect.rs` (FR-007)
- [ ] T005 [US2] `bench/micro/hashmap-specialized`: generic map against a hand-specialized one (SC-002)

## Phase 2: escape analysis (story 1, P1, M0)

- [x] T006 [US1] `crates/rtc-tests/analysis/escape-soundness/`: one program per row of `contracts/escape-rules.md`, expected regions; fail first (FR-003, FR-004, SC-003)
- [x] T007 [US1] `crates/rtc-analysis/src/escape/`: connection graphs, summaries, regions (FR-003, FR-004)
- [x] T008 [US1] `crates/rtc-analysis/src/escape/mod.rs`: inside-and-outside-request code: duplication or arena branch by the cost rule (FR-005)
- [x] T009 [US1] check of arena pointers stored in the heap, in development and release builds, lowered in `crates/rtc-lower/src/arena_check.rs`, with a test that a deliberately wrong annotation aborts with the types of both objects (FR-006)
- [ ] T010 [US1] arena share measurement on `examples/rest-api` and `examples/fullstack` (SC-001)

## Phase 3: calls (story 3, P2, M1)

- [x] T011 [US3] `crates/rtc-analysis/tests/devirt.rs` then `src/devirt.rs` (FR-008)
- [x] T012 [US3] `crates/rtc-analysis/tests/inline.rs` then `src/inline.rs` with the limits of `contracts/inlining.md` (FR-009)

## Phase 4: remaining passes (M1)

- [x] T013 [P] `crates/rtc-analysis/src/lib.rs`: integer inference pass tests and wiring with 004's `int_infer.rs` (FR-002)
- [x] T014 [P] `crates/rtc-analysis/src/purity.rs` with tests in `tests/passes.rs` (FR-011)
- [x] T015 [P] `crates/rtc-analysis/src/concat.rs` with tests in `tests/passes.rs` (FR-012)
- [x] T016 [P] `crates/rtc-analysis/src/dce.rs` with tests in `tests/passes.rs` (FR-010)
- [x] T017 `crates/rtc-analysis/tests/analysis.rs`: determinism test: two runs and two thread counts give identical tables (FR-013)
- [x] T018 `crates/rtc-analysis/src/explain.rs`: the text of `rt build --explain` with its tests; 040 T009 wires the option (FR-014)

## Phase 5: closing

- [ ] T019 `docs/tracking.md`: full test suite in development builds with zero arena-escape aborts (SC-003)
- [ ] T020 analysis benchmark on `examples/modules-200` and coverage of `rtc-analysis` at 95 % (SC-004)
