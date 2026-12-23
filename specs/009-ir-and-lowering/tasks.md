# Tasks: 009 IR and lowering

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: story 1, the IR (P1)

- [x] T001 [US1] `crates/rtc-ir/tests/roundtrip.rs`: property tests of print and parse; fail first (FR-002)
- [x] T002 [US1] `crates/rtc-ir/src/types.rs`, `inst.rs`, `func.rs`: types and instruction families of `contracts/ir-types.md` (FR-001, FR-016)
- [x] T003 [US1] `printer.rs` and `parser.rs` (FR-002)
- [x] T004 [US1] `crates/rtc-ir/tests/verify_corpus/`: malformed IR with expected messages; then `verify.rs` (FR-003, SC-004)

## Phase 2: plain lowering (P1)

- [ ] T005 [US1] `crates/rtc-tests/lower/`: one program and expected IR per lowering rule: expressions, statements, destructuring, spread, optional chaining, templates, classes and vtables, closures by value and by cell, `for…of` loops, exceptions and `using`, allocation regions, module initialization and TDZ flags; fail first (FR-007, FR-008, FR-009, FR-010, FR-011, FR-014, FR-015, SC-001)
- [x] T006 [US1] `crates/rtc-lower/src/exprs.rs`, `stmts.rs`, `destructure.rs`, `strings.rs` (FR-010)
- [x] T007 [US1] `classes.rs`: structs, constructors, vtables, `super` (FR-009)
- [x] T008 [US1] `closures.rs`: capture by value and by cell, capture-free closures as function pointers (FR-008)
- [ ] T009 [US1] `iter.rs`: index loops for arrays, strings, maps, sets, collections; iterator protocol otherwise (FR-007)
- [ ] T010 [US1] M1, once 005 exists: `exceptions.rs` with 005 (FR-011)
- [x] T011 [US1] `alloc.rs` with regions from 008 and `arena_check.rs` (FR-014)
- [x] T012 [US1] `modules.rs`: per-module init functions in post-order, TDZ flags (FR-015)

## Phase 3: story 2, async (P1)

- [ ] T013 [US2] M1, once 020 exists: lowering tests of `async` with liveness across awaits; promise ordering programs in the corpus of 020; fail first (FR-004, FR-005)
- [x] T014 [US2] `crates/rtc-lower/src/async_sm.rs` (FR-004)
- [ ] T015 [US2] microtask queue per core and `then` ordering in `crates/rt-abi/src/promise.rs` (FR-005)
- [ ] T016 [US2] `generators.rs` for generators and async generators (FR-006)
- [ ] T017 [US2] `crates/rtc-codegen-cranelift/tests/awaiting.rs` and `docs/tracking.md`: memory per awaiting request measured with 50,000 requests (SC-002)

## Phase 4: story 3, preemption and safepoints (P1)

- [ ] T018 [US3] tests that loops and recursive functions get `preempt_check` and the other functions do not; scheduling test with a 10^9 loop; fail first (FR-012)
- [ ] T019 [US3] `crates/rtc-lower/src/preempt.rs`; the turns, their owners and the parked stacks in `crates/rt-abi/src/preempt.rs`, `microtasks.rs` and `promise.rs`; the arena of a parked turn in `crates/rt-gc/src/arena.rs`; the stacks on the engine's thread facility in `crates/rt-runtime/src/turns.rs` (FR-012, FR-013)
- [x] T020 [US3] `crates/rtc-ir/src/verify.rs`: safepoint placement and its verifier rule (FR-013, FR-003)
- [ ] T021 [US3] `docs/tracking.md`: latency measurement of short requests under the long loop (SC-003)

## Phase 5: client lowering and closing

- [x] T022 `crates/rtc-tests/lower/js/`: programs with `i32`, `i64` within and beyond ±2^53 and `u64`, with their expected JavaScript lowering; then `crates/rtc-lower/src/js_lowering.rs` (FR-017)
- [ ] T023 coverage of `rtc-ir` and `rtc-lower` at 95 % (SC-001)
- [x] T024 [US1] `crates/rtc-lower/src/inline.rs`: the calls that 008 marks inlined where they are, with the spans of their file, and the `number` variables that 008 holds as `i64`; the programs of the corpus give the same output with and without them (FR-010, SC-001)
- [x] T025 [US1] tests that fail first: `crates/rtc-tests/lower/overload-*.ts` with functions, methods, constructors, values, rest parameters, type parameters, promises and results that no overload gives; `crates/rtc-tests/types/m1/class-overloads.ts` (FR-018)
- [x] T026 [US1] `crates/rtc-lower/src/overloads.rs`: the function that answers for the overloads and the checked result of each call; the checker keeps the type of each implementation and the overload of each call (FR-018)
- [x] T027 [US2] tests that fail first: `crates/rtc-tests/std/promise-thenables.ts`, `thenable-kinds.ts`, `thenable-edges.ts` and `thenable-order.ts`, whose expected output is the one of Node; `crates/rtc-tests/lower/thenables.ts` and `throws-thenable-unknown.ts` (FR-019)
- [x] T028 [US2] `crates/rtc-lower/src/thenables.rs` and `adopted` in `std/lang/promise.ts`: the promise that stands for an object with a `then` and the test of a value that may be one; the analysis keeps those objects in the heap (FR-019)
- [x] T029 [US1] tests that fail first: `crates/rtc-tests/std/explicit-iterators.ts` and `explicit-iterator-kinds.ts`, whose expected output is the one of Node, and `crates/rtc-tests/lower/explicit-iterator.ts`; then `std/lang/iterable.ts` and `crates/rtc-types/src/lang_iterables.rs`: `[Symbol.iterator]()` of a list and of an `Iterable` that may be one (FR-007)
- [x] T030 [US1] tests that fail first: `crates/rtc-tests/std/rest-parameters.ts`, `rest-as-value.ts` and `rest-overrides.ts`, whose expected output is the one of Node, and `rest-missing.ts`; `crates/rtc-tests/lower/rest-functions.ts`; `crates/rtc-tests/types/m1/union-rests.ts` (FR-020)
- [x] T031 [US1] `rest` in the signature of `crates/rtc-ir/src/types.rs` and in the text format; `crates/rtc-lower/src/rests.rs`: the arguments of a function, a method or a slot whose rest parameter is not where the call has it (FR-020)
