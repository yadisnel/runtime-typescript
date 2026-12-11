# Tasks: 059 Dependencies

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `crates/rt-pkg/tests/`: e2e with registry, path and git packages and an offline rebuild; fail first (FR-004, FR-009, SC-002)
- [ ] T002 [US2] `crates/rt-pkg/tests/`: conflict fixtures; fail first (FR-002, FR-003)
- [ ] T003 [US3] `crates/rt-pkg/tests/`: advisory fixture; fail first (FR-008)

## Phase 2: the resolver and commands
- [ ] T004 [US1] `crates/rt-pkg` and `crates/rt-cli/src/cmd/deps.rs`: `rt add`, `rt remove`, `rt update`, `rt tree`, `rt outdated`, `rt audit`, `rt vendor`, `dependency spec` (FR-001, FR-002, FR-004, FR-006, FR-007, FR-008, FR-009)
- [ ] T005 `crates/rt-pkg/src/pubgrub.rs`: resolution with conflict explanations (FR-002)
- [ ] T006 `crates/rt-pkg/src/lock.rs`: one version per package and lock writing with checksums (FR-003, FR-004)
- [ ] T007 package archive validation with `rt check` and no install scripts (FR-005)
- [ ] T008 `crates/rt-pkg/src/git.rs`: git fetching and pinning (FR-006)
- [ ] T009 `crates/rt-pkg/src/registry.rs`: npm refusal with alternatives (FR-007)

## Workspaces and module boundaries

- [ ] T010 [US4] workspace fixtures for `module::not-exported`, `module::internal`, `module::boundary` and `module::package-cycle`, each with its fixed version; fail first (FR-012, FR-013, FR-014, SC-004)
- [ ] T011 [US5] 30-member workspace fixture with `--affected` expectations; fail first (FR-011, FR-017, SC-005)
- [ ] T012 [US6] `crates/rt-cli/tests/module_new.rs`: template test; fail first (FR-018, SC-006)
- [ ] T013 [US4] `crates/rt-pkg/src/workspace.rs`, `crates/rtc-resolve/src/boundaries.rs` and `crates/rt-cli/src/cmd/module.rs`: `[workspace]`, `[workspace.dependencies]`, `workspace member reference`, `exports`, `internal visibility`, `[boundaries]`, `[workspace.boundaries]`, `module cycles`, `rt tree --modules`, `rt check --boundaries`, `rt module new`, `workspace commands`, `module::not-exported`, `module::internal` (FR-010, FR-011, FR-012, FR-013, FR-014, FR-016, FR-017, FR-018)
- [ ] T014 [US4] `crates/rt-pkg/src/workspace.rs`, `crates/rtc-resolve/src/boundaries.rs` and `crates/rt-cli/src/cmd/module.rs`: `module::boundary`, `module::package-cycle` (FR-010, FR-013, FR-014)
- [ ] T015 one lock, one cache and member resolution in `crates/rt-pkg/src/workspace.rs` (FR-011)
- [ ] T016 boundary checks on the module graph in `crates/rtc-resolve/src/boundaries.rs`, wired into `rt check`, `rt build` and `rt lsp` (FR-013)
- [ ] T017 `e2e/tests/boundaries.rs`: test that boundaries leave the executable byte for byte unchanged (FR-015)
- [ ] T018 `rt tree --modules` text, dot and JSON output (FR-016)
- [ ] T019 publication of `exports` and `@internal` with 061 and 062 (FR-019)
- [ ] T020 `docs/tracking.md`: boundary-check timing on the 30-member fixture (SC-005)
- [ ] T021 every workspace diagnostic fixture and its fixed version green in `rt check`, `rt build` and the language server (SC-004)
## Phase 3: closing
- [ ] T022 `docs/tracking.md`: resolution speed (SC-003)
- [ ] T023 coverage of `rt-pkg` at 95 % (SC-001)

