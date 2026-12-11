# Tasks: 044 Server functions

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/http/fn/tests/`: form and island tests with JavaScript on and off; CSRF corpus; fail first (FR-006, SC-003)
- [ ] T002 [US2] `std/http/fn/tests/`: crafted-client validation tests; fail first (FR-005)
- [ ] T003 [US3] `std/http/fn/tests/`: stream reconnection test; fail first (FR-009)
- [ ] T004 [US4] `std/http/fn/tests/`: task retry and shutdown tests; fail first (FR-010)

## Phase 2: the functions
- [ ] T005 [US1] `std/http/fn/` and `crates/rtc-lower/src/server_fn.rs`: `query`, `action`, `stream`, `task`, `Task.prototype.enqueue`, `Query.prototype.call`, `Action.prototype.call`, `redirect`, `invalidate`, `FnError` (FR-001, FR-002, FR-004, FR-005, FR-009, FR-010)
- [ ] T006 `crates/rtc-lower/src/server_fn.rs`: route, stub, validator and serializer generation (FR-001, FR-002)
- [ ] T007 `crates/rtc-lower/src/server_fn.rs`: server-only module enforcement with 006 and 043 (FR-003)
- [ ] T008 hash naming, `/_rt/fn` and the 409 reload path (FR-004)
- [ ] T009 CSRF tokens in `Form`, the client runtime and the action handler (FR-006)
- [ ] T010 `std/http/fn/action.ts`: limits per action (FR-007)
- [ ] T011 `std/ui/client/fn.ts`: invalidation and loader re-run in the client runtime (FR-008)
- [ ] T012 `std/http/fn/mod.ts`: metrics and spans per function (FR-011)

## Forms and optimistic UI

- [ ] T013 [US5] `std/http/fn/tests/`: browser tests of the sign-up form with JavaScript on and off; fail first (FR-013, FR-014, SC-004)
- [ ] T014 [US6] `std/http/fn/tests/`: optimistic comment test with failures; fail first (FR-015, SC-005)
- [ ] T015 [US5] `std/ui/forms.ts` and `std/http/fn/form_action.ts`: `useActionState`, `useOptimistic`, `useFormStatus`, `ActionResult`, `formAction`, `Form state without JavaScript`, `Field`, `uploadProgress` (FR-012, FR-013, FR-014, FR-015, FR-016)
- [ ] T016 `std/http/fn/form_action.ts`: flash cookie sealing and size limit (FR-014)
- [ ] T017 `std/http/fn/csrf.ts`: CSRF on form actions (FR-017)
- [ ] T018 axe checks on `examples/fullstack` forms (FR-016, SC-006)

## Scheduled jobs

- [ ] T019 [US7] `std/http/fn/tests/`: three-replica single-runner tests with each backend and a controlled clock; fail first (FR-020, SC-007, SC-009)
- [ ] T020 [US7] `std/jobs/` and `crates/rt-cli/src/cmd/jobs.rs`: `schedule`, `JobContext`, `single runner`, `missed runs`, `rt jobs`, `/_rt/jobs` (FR-018, FR-019, FR-020, FR-021, FR-022)
- [ ] T021 `crates/rt-cron` copied from `viuzi-cron` without `thiserror`, over `rt-tz` (FR-019)
- [ ] T022 cron parser with time zones and the `job::bad-cron` diagnostic (FR-019)
- [ ] T023 `std/jobs/mod.ts`: overlap, timeout, retry and catch-up policies (FR-021)
- [ ] T024 `std/jobs/record.ts`: run records (FR-022)
- [ ] T025 M4, once 054 exists: `std/jobs/leader.ts`: shutdown behaviour with 054 (FR-023)
- [ ] T026 `std/jobs/tests/`: every jobs entry tested with the four backends (SC-008)
## Phase 3: closing
- [ ] T027 `docs/tracking.md`: round-trip overhead measurement (SC-002)
- [ ] T028 `docs/tracking.md`: coverage at 95 % (SC-001)

