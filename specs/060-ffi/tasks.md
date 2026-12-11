# Tasks: 060 FFI with Rust crates and C libraries

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `crates/rt-export/tests/`: the section 11.2 example crate and route test; fail first (FR-002, FR-003)
- [ ] T002 [US2] `crates/rt-export/tests/`: zlib declaration test; fail first (FR-006)

## Phase 2: FFI
- [ ] T003 [US1] `crates/rt-export`, `crates/rtc-ffi` and `crates/rt-cli/src/crates.rs`: `rt::export`, `crate:<name>`, `type mapping`, `c library declarations`, `[crates]` (FR-001, FR-002, FR-004, FR-005)
- [ ] T004 `crates/rt-export-syn`: import `syn`, `quote` and `proc-macro2` with their tests, used only by `rt-export` (FR-002)
- [ ] T005 `crates/rtc-ffi/src/shim.rs`: panic catching at shims (FR-005)
- [ ] T006 `crates/rt-cli/src/crates.rs`: registry crate caching (FR-007)
- [ ] T007 `ffi::static-mut` warning (FR-008)

## Phase 3: closing
- [ ] T008 `docs/tracking.md`: call cost and type round trips (SC-002, SC-003)
- [ ] T009 `docs/tracking.md`: coverage at 95 % (SC-001)
