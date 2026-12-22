# Tasks: 007 Type checker

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: agreement gate first

- [x] T001 `crates/xtask/src/tsc_agree.rs`: runs both checkers, compares acceptance and error positions, `--select` writes `selection.tsv`; tests on fixture programs (FR-010, FR-011)
- [x] T002 fetch the conformance tests of the pinned version through `scripts/fetch-pinned.sh` with SHA-256; selection computed and committed (FR-011)

## Phase 2: story 1 and 2, M0 coverage (P1)

- [x] T003 [US1] rt corpus for M0 type errors (one program per `type::` code that M0 constructs can raise); fail first (FR-005, FR-012)
- [x] T004 [US1] `crates/rtc-types/src/binder.rs` and `intern.rs`: scopes, symbols, interned types (FR-001)
- [x] T005 [US1] `check_decl.rs` and `check_expr.rs` for functions, primitives, object types, arrays, tuples, strings, control flow (FR-001, FR-012)
- [x] T006 [US1] `contextual.rs` and `infer.rs`: contextual typing, literal widening, `const` contexts (FR-002)
- [x] T007 [US1] `flow.rs`: control-flow graph, narrowing, definite assignment (FR-003)
- [x] T008 [US1] `relate.rs`: assignability, excess property checks, relation cache (FR-004)
- [x] T009 [US1] `codes.rs` with every row of `contracts/type-codes.md` and the test that keeps both equal (FR-005)
- [x] T010 [US2] `ir.rs`: typed IR of `contracts/typed-ir.md` with the test that no type variable stays unresolved (FR-007, SC-004)
- [x] T011 [US2] `strict_rules.rs`: the 003 rules over the typed IR, ordered after type errors (FR-006)

## Phase 3: M1 coverage (P1)

- [x] T012 [US1] `crates/rtc-tests/types/`: rt corpus for M1 constructs; fail first (FR-012)
- [x] T013 [US1] `classes.rs`: classes, visibility, abstract, override, nominal private members, and the rule `strict::object-coercion` that needs them (FR-001, FR-004, FR-006)
- [x] T014 [US1] `generics.rs`: constraints, defaults, `const` type parameters, inference at calls, instantiation cache, and the rules `strict::generic-depth`, `strict::object-spread` and `strict::unknown-escape` that need them (FR-001, FR-002, FR-006)
- [x] T015 [US1] `crates/rtc-types/src/flow.rs`: unions, intersections, discriminants, exhaustiveness (FR-001, FR-003)
- [x] T016 [US1] `crates/rtc-types/src/generics.rs`: mapped, conditional, template literal and utility types (FR-001)
- [x] T017 [US1] `crates/rtc-types/src/check_expr.rs`: closures, async, generators, exceptions, enums (FR-001)

## Phase 4: M3 coverage (P1)

- [x] T018 [US1] `jsx.rs`: element types and props with `rt:ui` declarations (FR-001, FR-012)
- [x] T019 [US1] `decorators.rs`: standard decorator contexts, and the rules `strict::decorator-shape` and `strict::legacy-decorator` (FR-001, FR-006, FR-012)

## Phase 5: story 3, incremental and speed (P2)

- [x] T020 [US3] `summary.rs`: module summaries and their hashes; tests that a body change does not recheck importers (FR-009)
- [x] T021 [US3] `crates/rtc-types/src/summary.rs`: cached checking of standard library and crate declarations (FR-008)
- [ ] T022 [US3] benchmarks on `examples/modules-200`, full and incremental (SC-003)

## Phase 6: closing

- [ ] T023 agreement gate at zero false acceptances and the position agreement of SC-002, with `known-differences.md` written (SC-001, SC-002)
- [x] T024 coverage of `rtc-types` at 95 % (SC-001)
- [x] T025 [US2] `crates/rtc-types/src/ir.rs`: `Program::context_of(file, span)`, the type an object literal is given to or an object pattern takes apart, for the names of 064 (FR-007)
