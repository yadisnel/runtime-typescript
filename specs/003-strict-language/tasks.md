# Tasks: 003 Strict language

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

The programs of the suite are the tests of the compiler specifications; each is written before the compiler supports
it and is marked with its milestone.

## Phase 1: runner and templates

- [x] T001 `crates/xtask/tests/strict_suite.rs`: runner tests on a fixture suite with one passing and one failing program of each kind (FR-027)
- [x] T002 `crates/xtask/src/strict_suite.rs`: compile, run, compare output; compare diagnostics byte for byte; compile `.fixed.ts`; `--release`, `--row`, `--code` (FR-027, SC-003)
- [x] T003 [P] `crates/rt-project/templates/new/tsconfig.json` and its test against `contracts/project-config.md` (FR-001, FR-025)
- [x] T004 [P] `crates/rt-project/templates/new/rt-env.d.ts` with `i32`, `i64`, `u8`, `u32`, `u64`, `f32`, `f64`, `Ctx`, `comptime`, `RtEnv` (FR-025)
- [x] T005 `crates/xtask/src/strict_suite.rs`: run the official compiler on every accepted program and every `.fixed.ts` (FR-001, SC-002)

## Phase 2: story 1, accepted programs (P1)

- [x] T006 [US1] `crates/rtc-tests/strict/accepted/`: M0 rows: primitives, literals, interfaces and aliases, tuples, object literals, optional fields, functions and arrows, default and rest parameters, destructuring, spread, template literals, control flow, labels, enums, literal-key index reads, `as const`, `satisfies` (FR-002, FR-012, FR-022, SC-001)
- [x] T007 [US1] M1 rows: generics, mapped and conditional types, classes with every member kind, discriminated unions, narrowing forms, closures, `async`, generators, `for await`, `using`, `try`, non-null assertion, well-known symbols, `Object.keys`, `Object.values`, `Object.entries`, `Object.freeze`, `import.meta`, `new.target`, `debugger`, circular imports (FR-005, FR-006, FR-007, FR-008, FR-009, FR-010, FR-011, FR-014, FR-019, FR-023, FR-024)
- [ ] T008 [US1] M3 rows: standard decorators, JSX, client `import()` (FR-020, FR-021, FR-026)
- [x] T009 [US1] limited rows within their limits: object spread, narrowed `unknown`, `JSON.parse` narrowing, top-level `await` in `main.ts`, checked downcasts, `==` with `null` (FR-003, FR-013, FR-015, FR-017)
- [x] T010 [US1] array semantics programs: out-of-bounds read, append at `length`, `ERR_INDEX_GAP` on gaps and on `length` growth (FR-018)

## Phase 3: story 2, rejected programs (P1)

- [x] T011 [US2] `crates/rtc-tests/strict/rejected/`: one program, `.expected` and `.fixed.ts` per code of the "Rejected" table (FR-004, SC-003)
- [x] T012 [US2] `crates/rtc-tests/strict/rejected/`: one program per code of the "Accepted with limits" table beyond its limit (FR-003, SC-003)
- [x] T013 [US2] edge cases: `unknown-escape` in a generic, `generic-depth`, literal-union key accepted (FR-003, FR-005)

## Phase 4: story 3, editor agreement (P2)

- [ ] T014 [US3] `e2e/tests/new_project_tsc.rs`: `rt new`, import every `rt:*` module, run the official compiler; exit 0 (FR-001, FR-025)
- [x] T015 [US3] `project::tsconfig-drift` warning test in `crates/rt-cli/tests/check.rs` (FR-025)

## Phase 5: story 4, module state (P2)

- [ ] T016 [US4] `crates/rtc-tests/strict/accepted/module-state-per-core.ts` with a 4-core run in `e2e/` checking per-core counters (FR-016)
- [ ] T017 [US4] read-only sharing test: the `as const` table appears once in `.rodata` of the executable (FR-016)
- [x] T018 [US4] `strict::top-level-await` and `strict::shared-mutation` programs (FR-017, FR-016)

## Phase 6: closing

- [ ] T019 survey compile of `examples/` with no `strict::*` diagnostic (SC-004)
- [ ] T020 suite in development and release builds on both targets; timing recorded in `docs/tracking.md` (SC-001)
- [x] T021 coverage of `crates/xtask/src/strict_suite.rs` and the project templates at 95 % of lines, functions and branches (SC-001)
