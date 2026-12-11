# Tasks: 038 `rt:log`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/log/tests/`: buffer, flusher, format, rotation by size and retained file count tests; fail first (FR-002, FR-003, FR-006)
- [ ] T002 [US2] `std/log/tests/`: redaction tests at every depth; fail first (FR-005)

## Phase 2: the module
- [ ] T003 [US1] `std/log/` and `crates/rt-std-log`: `log`, `Logger.prototype.trace`, `Logger.prototype.debug`, `Logger.prototype.info`, `Logger.prototype.warn`, `Logger.prototype.error`, `Logger.prototype.fatal`, `Logger.prototype.child`, `Logger.prototype.enabled`, `Logger.prototype.withLevel`, `logger`, `configureLog`, `LogLevel`, `LogFields` (FR-001, FR-003, FR-004, FR-005, FR-006)
- [ ] T004 `crates/rt-std-log/src/ring.rs` and `flusher.rs` on the engine's log infrastructure (FR-002)
- [ ] T005 `fatal` path and shutdown flush (FR-007)
- [ ] T006 `console` routing (FR-008)

## Phase 3: closing
- [ ] T007 `docs/tracking.md`: latency cost measurements (SC-002, SC-003)
- [ ] T008 `docs/tracking.md`: coverage at 95 % (SC-001)
