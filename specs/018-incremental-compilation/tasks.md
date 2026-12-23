# Tasks: 018 Incremental compilation and cache

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: story 1, incremental rebuilds (P1)

- [x] T001 [US1] `crates/rtc-driver/tests/incremental.rs`: body change, signature change, option change, statistics of rebuilt modules; fail first (FR-001, FR-002, FR-003)
- [x] T002 [US1] `crates/rtc-cache/src/key.rs` and `store.rs`: keys, layout, checksums (FR-002, FR-004, FR-009)
- [ ] T003 [US1] `crates/rtc-driver/src/stages.rs`: cache lookups per stage, whole-program facts in codegen keys (FR-001, FR-003)
- [x] T004 [US1] `crates/rtc-cache/tests/`: concurrent builds and corruption tests (FR-005, FR-009, SC-003)
- [x] T005 [US1] `rt build --timings` (FR-008)

## Phase 2: story 2, shared artefacts (P2)

- [ ] T006 [US2] user cache for `std/` and dependencies; registry IR download with hash check (FR-004, FR-007)
- [x] T007 [US2] `rt clean`, `rt clean --global` and trimming by size (FR-006)

## Phase 3: closing

- [ ] T008 `dev-cycle` and no-change rebuild measurements (SC-001, SC-002)
- [ ] T009 coverage of `rtc-cache` and `rtc-driver` at 95 % (SC-003)

## Phase 4: a build without changes (story 1)

- [x] T010 [US1] `crates/rt-project/tests/trace.rs` and `crates/rt-cli/tests/rebuild.rs` first, then `crates/rt-project/src/trace.rs` and `crates/rt-cli/src/record.rs`: the record of a build and the build that finds nothing changed (FR-010, SC-002)
