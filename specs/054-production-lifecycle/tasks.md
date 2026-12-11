# Tasks: 054 Production life cycle

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] startup timing and failed-configuration tests in `e2e/tests/startup.rs`; fail first (FR-002, FR-003, SC-001)
- [ ] T002 [US2] shutdown under load in `e2e/tests/shutdown.rs`; fail first (FR-004, FR-005, SC-002)
- [ ] T003 [US3] `e2e/tests/handover.rs`: handover under load; fail first (FR-007)
- [ ] T004 [US4] `e2e/tests/faults.rs`: fault injection tests; fail first (FR-009, SC-003)

## Phase 2: the life cycle
- [ ] T005 [US1] `std/http/lifecycle.ts` and `crates/rt-runtime/src/app.rs`: `onStart`, `onStop`, `onReload`, `<app> --rt-info`, `<app> --rt-licenses`, `<app> --handover`, `<app> --check-config`, `RT_* variables` (FR-001, FR-002, FR-005, FR-007)
- [ ] T006 `crates/rt-runtime/src/app.rs`: the startup sequence with migrations on core 0 (FR-002)
- [ ] T007 `crates/rt-runtime/src/shutdown.rs`: shutdown sequence with protocol-specific closing (FR-004, FR-005)
- [ ] T008 `crates/rt-runtime/src/app.rs`: second-signal exit (FR-006)
- [ ] T009 `crates/rt-runtime/src/app.rs`: request time limit cancellation (FR-008)
- [ ] T010 `crates/rt-runtime/src/systemd.rs`: systemd notifications and watchdog (FR-010)
- [ ] T011 `FROM scratch` image test (FR-011)

## Phase 3: closing
- [ ] T012 measurements recorded in `docs/tracking.md` (SC-001, SC-002)
- [ ] T013 `contracts/reserved-paths.md` enforced: `route::reserved` for application routes under `/_rt/`, default state and access of every reserved path tested (FR-012)
- [ ] T014 coverage of `crates/rt-runtime/src/{app.rs, shutdown.rs, systemd.rs}` and `std/http/lifecycle.ts` at 95 % of lines, functions and branches (SC-001)
