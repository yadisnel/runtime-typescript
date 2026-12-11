# Tasks: 062 `rt doc`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `crates/rt-doc/tests/`: fixture package with documented and undocumented exports and examples; fail first (FR-002, FR-003)
- [ ] T002 [US2] OpenAPI validation test on `examples/rest-api`; fail first (FR-005)

## Phase 2: the generator
- [ ] T003 [US1] `crates/rt-doc`: `rt doc`, `doc comments`, `rt test --doc`, `openapi` (FR-001, FR-002, FR-003, FR-005)
- [ ] T004 `crates/rt-doc/src/html.rs`: static HTML with search index and no JavaScript dependency (FR-004)
- [ ] T005 `crates/rt-lint/src/rules/`: doc prose lint rule wired with 063 (FR-006)

## Development with AI agents (D-055)

- [ ] T006 `rt doc --llms` with the completeness test against the API contracts and the compile check of every example (FR-007, SC-004)
- [ ] T007 `crates/xtask/src/release.rs`: publication of the standard library documentation with each release and the Context7 submission, done with the owner's authorization (FR-008)
## Phase 3: closing
- [ ] T008 `docs/tracking.md`: generation of the standard library reference and its timing (SC-001, SC-003)
- [ ] T009 coverage of `rt-doc` at 95 % (SC-002)

