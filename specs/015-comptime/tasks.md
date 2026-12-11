# Tasks: 015 Compile-time evaluation

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: story 1, tables at build time (P1)

- [ ] T001 [US1] `crates/rtc-tests/comptime/`: primes table, file reading, capture errors, non-serializable results, thrown errors; fail first (FR-001, FR-002, FR-008)
- [ ] T002 [US1] `crates/rtc-comptime/src/find.rs` and `check.rs` (FR-001, FR-002)
- [ ] T003 [US1] `crates/rtc-comptime/src/worker.rs`: worker program built with Cranelift for the host (FR-003)
- [ ] T004 [US1] `crates/rtc-comptime/src/serialize.rs`: results to read-only constants (FR-006)
- [ ] T005 [US1] `crates/rtc-comptime/tests/`: removal of comptime-only functions, symbol test (FR-007, SC-003)
- [ ] T006 [US1] `std/comptime/`: fixed clock, seeded random, available modules (FR-005)

## Phase 2: story 2, confinement (P1)

- [ ] T007 [US2] `crates/rtc-comptime/tests/`: denial tests for network, write, undeclared read, process creation, timeout, memory, and a kernel without Landlock; fail first (FR-004, FR-005, SC-001)
- [ ] T008 [US2] `crates/rt-cli/src/sandbox.rs`: Landlock rules, seccomp filter, rlimits, timeout (FR-004)
- [ ] T009 [US2] `[comptime]` keys of `contracts/comptime-config.md` read from projects and packages (FR-004)

## Phase 3: cache and reuse

- [ ] T010 `crates/rtc-comptime/src/cache.rs` with invalidation on read-file changes (FR-009, SC-002)
- [ ] T011 `crates/rtc-comptime/src/lib.rs`: static pages and route tables through the same path (FR-010)
- [ ] T012 coverage of `rtc-comptime` and `sandbox.rs` at 95 % (SC-001)
