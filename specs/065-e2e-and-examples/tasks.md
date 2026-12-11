# Tasks: 065 System tests and examples

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: harness
- [ ] T001 `e2e/run.sh` and `e2e/compose.yaml` with the services (FR-004)
- [ ] T002 `crates/xtask/src/e2e_coverage.rs` reading `covers` comments (FR-005)

## Phase 2: examples and suites
- [ ] T003 [US1] `examples/` and `e2e/`: `examples/hello`, `examples/rest-api`, `examples/fullstack`, `examples/modules-200`, `examples/techempower`, `e2e/run.sh`, `e2e suite cli`, `e2e suite examples`, `e2e suite lifecycle`, `e2e suite security`, `e2e suite editors` (FR-001, FR-002, FR-003, FR-004)
- [ ] T004 [US1] `examples/fullstack` features of FR-003 with browser tests (FR-003)
- [ ] T005 [US1] `e2e/tests/`: each example through check, lint, test and build in both modes on both targets (FR-002)
- [ ] T006 [US2] `.github/workflows/ci.yml`: the suites in CI through the workflow of 001 (FR-004)

## Phase 3: closing
- [ ] T007 milestone runs recorded in `docs/tracking.md` (SC-001, SC-002)
- [ ] T008 `docs/tracking.md`: e2e coverage report with no gap (SC-003)
- [ ] T009 M4: production deployment of `registry/` with the owner's authorization (FR-006)
