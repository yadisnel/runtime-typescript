# Tasks: 048 `rt:validate`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [x] T001 [US1] `crates/rtc-tests/std/validate/` and `crates/rt-cli/tests/validated_types.rs`: validation corpus; fail first (FR-002, FR-004)
- [x] T002 [US2] `crates/rtc-tests/std/validate/messages.ts`: Spanish message tests; fail first (FR-005)

## Phase 2: the module
- [x] T003 [US1] `std/validate/` and `crates/rtc-lower/src/validate_gen.rs`: `validate`, `tryValidate`, `is`, `validator`, `Validator`, `ValidationError`, `ValidationIssue`, `ValidationParams`, `IssueCode`, `Min`, `Max`, `MinLength`, `MaxLength`, `Pattern`, `Email`, `Url`, `Uuid`, `Iso8601` (FR-001, FR-002, FR-003, FR-004, FR-007)
- [x] T004 [US1] `std/validate/` and `crates/rtc-lower/src/validate_gen.rs`: `Trim`, `Integer`, `Custom`, `custom`, `Refinement`, `messages`, `followLocale`, `jsonSchema` (FR-001, FR-003, FR-005, FR-006)
- [x] T005 validator generation in `crates/rtc-lower/src/validate_gen.rs` with no allocation on success (FR-002)
- [x] T006 `crates/rtc-tests/strict/accepted/`: refinement brands accepted by the official compiler, checked by 003's suite (FR-003)

## Phase 3: closing
- [ ] T007 `docs/tracking.md`: speed measurement and JSON Schema cross-check (SC-002, SC-003)
- [ ] T008 `docs/tracking.md`: coverage at 95 % (SC-001)
