# Tasks: 020 Differential tests

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: story 1, corpora (P1)

- [ ] T001 [US1] `crates/xtask/tests/differential.rs`: runner tests with a same, a different and a divergence fixture; fail first (FR-002, FR-004)
- [ ] T002 [US1] `crates/xtask/src/differential/runner.rs`: both builds, emit through the official TypeScript compiler, the engine run, comparison, verdicts; a fixture with an `enum`, a parameter property and a decorator runs on both sides (FR-002, FR-004)
- [ ] T003 [US1] `scripts/fetch-pinned.sh` entry for the reference engine (FR-008)
- [ ] T004 [US1] corpora for `numbers`, `strings`, `arrays`, `collections`, `objects`, `classes`, `closures` (FR-001)
- [ ] T005 [US1] corpora for `async`, `generators`, `exceptions`, `json`, `dates`, `regexp`, `intl`, `iterators`, `typed-arrays`, `modules`, `stdlib-ts` (FR-001)
- [ ] T006 [US1] `crates/rtc-tests/differential/shims/` for the Rust-backed modules, with their own tests against rt (FR-003)
- [ ] T007 [US1] one annotated program per divergence of `docs/js-divergences.md` (FR-004, SC-003)
- [ ] T008 [US1] `crates/xtask/src/differential/runner.rs`: nondeterminism check and float tolerance annotation (FR-002)

## Phase 2: story 2, generated programs (P2)

- [ ] T009 [US2] `crates/xtask/src/differential/generator.rs` with the grammar of `contracts/generator.md` and integer bounds; generated programs checked by both checkers (FR-005, FR-007)
- [ ] T010 [US2] `minimize.rs`: delta debugging and saving to `found/` (FR-006)
- [ ] T011 [US2] `crates/rtc-tests/differential/found/`: 10^6 generated programs run; every difference fixed or listed as a divergence (SC-002)

## Phase 3: closing

- [ ] T012 gate wired into `cargo xtask ci` with 10,000 generated programs; corpora green on both targets (SC-001)
- [ ] T013 coverage of `crates/xtask/src/differential/` at 95 % of lines, functions and branches (SC-001)
