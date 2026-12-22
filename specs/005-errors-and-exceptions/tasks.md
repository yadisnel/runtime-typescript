# Tasks: 005 Errors and exceptions

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: story 1, semantics (P1)

- [ ] T001 [US1] exception corpus programs: nested `finally`, `return` in `finally`, rethrow, across `await`, `using` with `SuppressedError`, `Promise.any` with `AggregateError`; fail first (FR-003, FR-004, FR-010)
- [ ] T002 [US1] checker rules for `throw` and `catch` types in `crates/rtc-types/src/exceptions.rs` (FR-001, FR-002)
- [ ] T003 [US1] `crates/rtc-lower/src/exceptions.rs`: landing pads, `finally` cleanup paths, `using` disposal (FR-003, FR-004)
- [ ] T004 [US1] `crates/rt-abi/src/unwind.rs`: `rt_personality`, LSDA reading, the toolchain's static `libunwind.a` (FR-005)
- [ ] T005 [US1] `std/lang/errors.ts` and `crates/rt-abi/src/error.rs`: `Error`, `Error.prototype.toString`, `Error.stackTraceLimit`, `TypeError`, `RangeError`, `SyntaxError`, `ReferenceError`, `URIError`, `EvalError`, `AggregateError`, `SuppressedError` (FR-010, FR-017)

## Phase 2: story 2, zero cost (P1)

- [x] T006 [US2] `crates/rtc-codegen-cranelift/tests/calls.rs`: generated-code comparison test of a function with and without `try` for Cranelift (FR-006)
- [ ] T007 [US2] the 10^8-call benchmark and the throw-catch microbenchmark in `bench/micro/exceptions` (SC-002, SC-003)

## Phase 3: story 3, uncaught errors (P1)

- [ ] T008 [US3] `crates/rt-abi/tests/uncaught.rs`: handler, middleware, loader, task, stream, module init, `main`, unhandled rejection; fail first (FR-012, FR-013, FR-014, FR-015)
- [x] T009 [US3] `crates/rt-abi/src/rejection.rs`: per-core tracking at the microtask checkpoint (FR-015)
- [ ] T010 [US3] exit sequence for module init and `main` failures in `crates/rt-runtime/src/app.rs` (FR-014)
- [ ] T011 [US3] M2, once 033 exists: development and release 500 bodies, served by 033's error hook, with tests by `Accept` (FR-016, FR-012)
- [ ] T012 [US3] load test with 10 % throwing requests in `e2e/tests/errors_under_load.rs` (SC-004)

## Phase 4: story 4, stack traces (P2)

- [ ] T013 [US4] stack capture by frame pointers and `stackTraceLimit` with tests (FR-007)
- [ ] T014 [US4] lazy symbolization through `.rt_lines`, format of `contracts/stack-format.md`, `Caused by:` chains, async frames, `RT_BACKTRACE=full` (FR-008, FR-009)
- [ ] T015 [US4] `crates/rt-abi/tests/`: stripped release build test of story 4 (FR-008)
- [ ] T016 [US4] deep recursion test then the prologue stack check of recursive functions in `crates/rtc-lower/src/stack_check.rs` throwing `ERR_STACK_OVERFLOW`, and the guard-page abort message for native overflows (FR-018)

## Phase 5: codes and closing

- [x] T017 `crates/rtc-tests/tests/error_codes.rs`: every thrown code is in the registry, none repeated (FR-011)
- [ ] T018 corpus on both targets and builds; coverage of `unwind.rs`, `error.rs`, `rejection.rs` at 95 % (SC-001)
