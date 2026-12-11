# Tasks: 049 `rt:i18n`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/i18n/tests/`: diagnostics corpus and MessageFormat tests; fail first (FR-002, FR-003)
- [ ] T002 [US2] `std/i18n/tests/`: negotiation tests; fail first (FR-004)

## Phase 2: the module
- [ ] T003 [US1] `std/i18n/` and `crates/rtc-lower/src/i18n_check.rs`: `defineMessages`, `Messages.prototype.t`, `Messages.prototype.has`, `useT`, `locale`, `setLocale`, `negotiate`, `formatNumber`, `formatDate`, `formatRelative`, `formatList`, `plural`, `displayName`, `compare` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006)
- [ ] T004 `crates/rtc-lower/src/i18n_check.rs`: compile-time key and placeholder checks (FR-002)
- [ ] T005 CLDR data per project locales from `rt-cldr` (FR-005)
- [ ] T006 `crates/rtc-lower/src/i18n_check.rs`: per-island message extraction (FR-006)
- [ ] T007 `std/i18n/messages.ts`: validation messages wired with 048 (FR-007)

## Phase 3: closing
- [ ] T008 `docs/tracking.md`: speed and size measurements (SC-002, SC-003)
- [ ] T009 `docs/tracking.md`: coverage at 95 % (SC-001)
