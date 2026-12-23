# Tasks: 005 Errors and exceptions

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: story 1, semantics (P1)

- [x] T001 [US1] exception corpus programs: nested `finally`, `return` in `finally`, rethrow, across `await`, `using` with `SuppressedError`, `Promise.any` with `AggregateError`; fail first (FR-003, FR-004, FR-010)
- [x] T002 [US1] checker rules for `throw` and `catch` types in `crates/rtc-types/src/strict_rules.rs` (FR-001, FR-002)
- [x] T003 [US1] `crates/rtc-lower/src/exceptions.rs`: landing pads and `finally` cleanup paths; `crates/rtc-lower/src/disposal.rs`: `using` disposal (FR-003, FR-004)
- [x] T004 [US1] `crates/rt-abi/src/unwind.rs`: `rt_personality`, LSDA reading, the toolchain's static `libunwind.a` (FR-005)
- [x] T005 [US1] `std/lang/errors.ts` and `crates/rt-abi/src/error.rs`: `Error`, `Error.prototype.toString`, `Error.stackTraceLimit`, `TypeError`, `RangeError`, `SyntaxError`, `ReferenceError`, `URIError`, `EvalError`, `AggregateError`, `SuppressedError` (FR-010, FR-017)

## Phase 2: story 2, zero cost (P1)

- [x] T006 [US2] `crates/rtc-codegen-cranelift/tests/calls.rs`: generated-code comparison test of a function with and without `try` for Cranelift (FR-006)
- [ ] T007 [US2] the 10^8-call benchmark and the throw-catch microbenchmark in `bench/micro/exceptions` (SC-002, SC-003)

## Phase 3: story 3, uncaught errors (P1)

- [ ] T008 [US3] `crates/rt-abi/tests/uncaught.rs`: handler, middleware, loader, task, stream, module init, `main`, unhandled rejection; fail first (FR-012, FR-013, FR-014, FR-015)
- [x] T009 [US3] `crates/rt-abi/src/rejection.rs`: per-core tracking at the microtask checkpoint (FR-015)
- [ ] T010 [US3] exit sequence for module init and `main` failures in `crates/rt-runtime/src/start.rs` and `memory.rs` (FR-014)
- [ ] T011 [US3] M2, once 033 exists: development and release 500 bodies, in `crates/rt-std-http/src/error_page.rs`, with tests by `Accept` in `crates/rt-std-http/tests/error_page.rs` (FR-016, FR-012)
- [ ] T012 [US3] load test with 10 % throwing requests in `e2e/tests/errors_under_load.rs` (SC-004)

## Phase 4: story 4, stack traces (P2)

- [x] T013 [US4] `crates/rt-abi/src/trace.rs`: stack capture by frame pointers and `stackTraceLimit` with tests (FR-007)
- [x] T014 [US4] `crates/rtc-codegen-harness/tests/stacks.rs` first, then `crates/rt-abi/src/backtrace.rs`: lazy symbolization through `.rt_lines`, format of `contracts/stack-format.md`, `Caused by:` chains, `RT_BACKTRACE=full` (FR-008, FR-009)
- [x] T015 [US4] `crates/rtc-codegen-harness/tests/stripped.rs`: `.rt_lines` of a stripped release executable, linked for both targets, has every function and line (story 4, FR-008)
- [ ] T016 [US4] deep recursion test (`crates/rtc-codegen-harness/tests/overflow.rs`) then the stack check at the entry of recursive functions in `crates/rtc-lower/src/stack_check.rs` throwing `ERR_STACK_OVERFLOW`, and the guard-page abort message for native overflows (`crates/rt-abi/tests/program_frames.rs`, on Linux) (FR-018)

## Phase 5: codes and closing

- [x] T017 `crates/rtc-tests/tests/error_codes.rs`: every thrown code is in the registry, none repeated (FR-011)
- [ ] T018 corpus on both targets and builds; coverage of `unwind.rs`, `error.rs`, `rejection.rs` at 95 % (SC-001)
- [x] T019 [US4] once 009 makes the state machines: the awaiting functions in the stack, marked `async`, in `crates/rt-abi/src/backtrace.rs` (FR-009)
- [ ] T020 [US4] `e2e/tests/stacks.rs`: the independent test of story 4 with the executables of `rt build`, in development, release and `--strip` (FR-008, FR-009)
