# Tasks: 040 CLI and project

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US2] `e2e/cli/`: conformance tests of global options, output streams and exit codes for every command; fail first (FR-002, FR-003, FR-004)
- [ ] T002 [US1] `e2e/tests/new_project.rs`: each template through check, test, lint and build; fail first (FR-005, SC-002)
- [x] T003 [US3] `crates/rt-cli/tests/`: manifest fixtures with expected diagnostics; fail first (FR-006, SC-003)

## Phase 2: the CLI
- [ ] T004 [US1] `crates/rt-cli/src/cmd/`: `rt new`, `rt init`, `rt check`, `rt build`, `rt run`, `rt clean`, `rt doctor`, `rt info`, `rt completions`, `rt help`, `rt version`, `rt.toml`, `rt.lock`, `rt-env.d.ts` (FR-001, FR-002, FR-003, FR-004)
- [ ] T005 `crates/rt-cli/src/main.rs`: argument parsing, global options, lazy loading of the compiler (FR-002, FR-011)
- [ ] T006 `crates/rt-project/templates/`: the three templates of `contracts/templates.md` (FR-005)
- [x] T007 `crates/rt-project/src/manifest.rs` and `schema.rs`: schema validation with suggestions (FR-006)
- [x] T008 `crates/rt-cli/src/lock.rs`: reading and writing `rt.lock` for 059 (FR-007)
- [ ] T009 `rt build` reporting and `--explain`, `--emit` wiring (FR-008)
- [ ] T010 `rt run` with cache (FR-009)
- [x] T011 `rt doctor` checks (FR-010)

## `rtx:*`, the experimental modules

- [x] T012 [US4] `crates/rt-cli/tests/`: fixture module lifecycle tests; fail first (FR-012, SC-005)
- [x] T013 [US4] `std/rtx/` and `crates/rt-cli/src/cmd/rtx.rs`: `rtx:*`, `rtx/README`, `rt rtx list`, `stabilization`, `removal` (FR-012, FR-013, FR-014, FR-015)
- [x] T014 README template and check in `cargo xtask check-rtx` (FR-013)
- [x] T015 `docs/decisions.md`: decision log entry template for stabilizations (FR-014)
- [x] T016 `crates/xtask/src/check_rtx.rs`: release notes check for announced removals (FR-015)
- [x] T017 semantic versioning check of `rt:*` exports between releases in `cargo xtask api-diff` (FR-016)
- [x] T018 `rt rtx list` test (SC-006)

## Development with AI agents (D-055)

- [x] T019 `crates/rt-project/templates/agents/`: `AGENTS.md`, `CLAUDE.md` and `.mcp.json` written by `rt new` and `rt init`; `rt agents update` with the marked-block test (FR-017, SC-007)
## Phase 3: closing
- [ ] T020 `docs/tracking.md`: startup time measurement (SC-004)
- [ ] T021 coverage of `rt-cli` at 95 % (SC-001)

