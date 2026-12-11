# Tasks: 004 Numbers and strings

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: story 1, native integers (P1)

- [ ] T001 [US1] `crates/rtc-tests/strict/accepted/numbers-*.ts` and `rejected/num-*.ts`: literals, widening matrix, mixed operands, narrowing errors, `/` and `%` on every integer type with negative operands, `idiv` and `irem`; fail first (FR-001, FR-002, FR-003, FR-004, FR-005)
- [ ] T002 [US1] `crates/rtc-types/src/numeric.rs`: types, literal range and fraction checks, widening matrix, operator result types (FR-001, FR-002, FR-003, FR-004, FR-005)
- [ ] T003 [US1] codegen test that the `sum` example uses integer adds only, inspected through the Cranelift IR dump (FR-001, SC-002)
- [ ] T004 [P] [US1] bitwise operators on every width and on `number` with `ToInt32` and `ToUint32` (FR-007)

## Phase 2: story 2, overflow (P1)

- [ ] T005 [US2] `crates/rtc-tests/overflow/`: programs that overflow each operator in development and release builds, with expected outputs (FR-006)
- [ ] T006 [US2] `crates/rtc-lower/src/overflow.rs`: checked arithmetic in development, wrapping in release; `ERR_INT_OVERFLOW`, `ERR_DIV_ZERO` (FR-006)

## Phase 3: story 3, integer inference (P1)

- [ ] T007 [US3] `crates/rtc-analysis/tests/int_infer.rs`: induction variables bounded by lengths inferred; unbounded growth, division, `-0` producers left as `f64` (FR-008)
- [ ] T008 [US3] `crates/rtc-analysis/src/int_infer.rs` (FR-008)
- [ ] T009 [US3] `crates/rtc-tests/differential/numbers/`: differential numeric corpus with inference on and off (FR-008, SC-001)

## Phase 4: formatting and parsing

- [ ] T010 [P] `crates/rt-abi/tests/num_format.rs`: edge values and 10^7 random doubles against outputs from the reference engine (FR-009, SC-003)
- [ ] T011 [P] `crates/rt-abi/src/num_format.rs`: `toString`, `toString(radix)`, `toFixed`, `toExponential`, `toPrecision`, integer printing (FR-009)
- [ ] T012 [P] `crates/rt-abi/tests/num_parse.rs` and fuzz target (FR-010, SC-003)
- [ ] T013 [P] `crates/rt-abi/src/num_parse.rs`: `Number`, `parseFloat`, `parseInt`, unary `+` (FR-010)
- [ ] T014 `crates/rtc-tests/strict/accepted/bigint-*.ts` with the `BigInt` vectors of test262 and `rejected/num-bigint-mix.ts` first; then the checker rules for `bigint` literals and mixed operands, and the lowering to the `bigint` entry points that 010 implements in `crates/rt-abi/src/bigint.rs` (FR-017)

## Phase 5: story 4, strings (P1)

- [ ] T015 [US4] `crates/rt-abi/tests/string.rs`: layout, lengths, ASCII flag, lazy index, astral indexes, lone surrogates, UTF-16-order comparison, U+FFFD on output; fail first (FR-011, FR-012, FR-013, FR-014)
- [ ] T016 [US4] `crates/rt-abi/src/string.rs`: creation, lengths, flags, hash, lazy index, comparison, WTF-8 to UTF-8 (FR-011, FR-012, FR-013, FR-014, SC-004)
- [ ] T017 [US4] read-only literals with precomputed fields and folded concatenation in `crates/rtc-lower/src/strings.rs` (FR-015)
- [ ] T018 [US4] `crates/rtc-tests/lower/`: append-buffer lowering for loop concatenation, with an escape test (FR-016)
- [ ] T019 [US4] `ERR_STRING_TOO_LONG` test (FR-011)

## Phase 6: closing

- [ ] T020 differential corpora on both targets and builds; the `sum` benchmark against Node 24 recorded in `docs/tracking.md` (SC-001, SC-002)
- [ ] T021 `docs/tracking.md`: coverage of the touched modules at 95 % (SC-001)
