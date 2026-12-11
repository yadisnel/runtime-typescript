# Tasks: 041 `rt dev`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `e2e/tests/dev_cycle.rs`: reload timing and zero-failure load; fail first (FR-003, FR-004, SC-001, SC-002)
- [ ] T002 [US2] `crates/rt-cli/tests/`: overlay tests with a headless browser; fail first (FR-005)
- [ ] T003 [US3] `crates/rt-cli/tests/`: HMR state test; fail first (FR-006)

## Phase 2: the loop
- [ ] T004 [US1] `crates/rt-cli/src/cmd/dev.rs` and `std/ui/client/dev.ts`: `rt dev`, `dev overlay`, `/_rt/dev/ws`, `rt dev --inspect` (FR-001)
- [ ] T005 `crates/rt-cli/src/watch.rs`: inotify watcher with debounce and manifest restarts (FR-002)
- [ ] T006 handover orchestration with 002's `handover_listen` and `handover_take` (FR-004)
- [ ] T007 `crates/rt-cli/src/handover.rs`: failure path keeping the old process (FR-005)
- [ ] T008 `crates/rtc-client/src/hmr.rs`: island replacement with state transfer (FR-006)
- [ ] T009 `crates/rtc-client/src/hmr.rs`: CSS replacement and disk assets (FR-007, FR-008)
- [ ] T010 `crates/rt-cli/src/cmd/dev.rs`: migrations on restart (FR-009)
- [ ] T011 `crates/rt-cli/src/cmd/dev.rs`: development-only endpoints check in release builds (FR-010)

## Phase 3: closing
- [ ] T012 `docs/tracking.md`: dev-cycle measurements recorded (SC-001, SC-002, SC-003)
- [ ] T013 coverage of `crates/rt-cli/src/cmd/dev.rs`, `watch.rs`, `handover.rs` and `crates/rtc-client/src/hmr.rs` at 95 % of lines, functions and branches (SC-001)
