# Tasks: 022 `rt:num`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [x] T001 [US1] `crates/rtc-tests/std/num/conversions.ts`, `parse.ts`, `wrapping-saturating.ts`, `sources.ts`, `operations.ts`, `bits.ts`, `bigint-helpers.ts`, `idiv-overflow.ts` and `abs-overflow.ts`: every conversion, limit and operation with boundary and error cases; fail first (FR-001, FR-002, FR-007)
- [x] T002 [US2] `crates/rt-abi/tests/decimal.rs` with `data/decimal.tsv`, and `crates/rtc-tests/std/num/decimal-values.ts`: operations on decimals with exact results; fail first (FR-004, SC-002)

## Phase 2: the module
- [x] T003 [US1] `std/num/mod.ts`: `i32`, `i64`, `u8`, `u32`, `u64`, `f32`, `f64`, `i32.wrapping`, `i32.saturating`, `i32.MIN`, `i32.MAX`, `i32.parse`, `i32.tryParse`, `i64.wrapping` (FR-001, FR-002)
- [x] T004 [US1] `std/num/mod.ts`: `i64.saturating`, `i64.MIN`, `i64.MAX`, `i64.parse`, `i64.tryParse`, `u8.wrapping`, `u8.saturating`, `u8.MIN`, `u8.MAX`, `u8.parse`, `u8.tryParse`, `u32.wrapping`, `u32.saturating`, `u32.MIN` (FR-002)
- [x] T005 [US1] `std/num/mod.ts`: `u32.MAX`, `u32.parse`, `u32.tryParse`, `u64.wrapping`, `u64.saturating`, `u64.MIN`, `u64.MAX`, `u64.parse`, `u64.tryParse`, `idiv`, `irem`, `imod`, `checkedAdd`, `checkedSub` (FR-002, FR-003)
- [x] T006 [US1] `std/num/mod.ts`: `checkedMul`, `wrappingAdd`, `wrappingSub`, `wrappingMul`, `saturatingAdd`, `saturatingSub`, `saturatingMul`, `popcount`, `leadingZeros`, `trailingZeros`, `rotateLeft`, `rotateRight`, `byteSwap`, `isPowerOfTwo` (FR-003)
- [x] T007 [US1] `std/num/mod.ts`: `abs`, `clamp`, `bigintModPow`, `bigintGcd`, `bigintSqrt`, `bigintBitLength`, `bigintToBytes`, `bigintFromBytes`, `decimal`, `decimal.from`, `decimal.fromNumber`, `decimal.parse`, `decimal.tryParse`, `decimal.ZERO` (FR-003, FR-004, FR-006)
- [x] T008 [US1] `std/num/mod.ts`: `decimal.ONE`, `decimal.prototype.add`, `decimal.prototype.sub`, `decimal.prototype.mul`, `decimal.prototype.div`, `decimal.prototype.rem`, `decimal.prototype.neg`, `decimal.prototype.abs`, `decimal.prototype.round`, `decimal.prototype.compare`, `decimal.prototype.equals`, `decimal.prototype.lt`, `decimal.prototype.lte`, `decimal.prototype.gt` (FR-004)
- [x] T009 [US1] `std/num/mod.ts`: `decimal.prototype.gte`, `decimal.prototype.isZero`, `decimal.prototype.sign`, `decimal.prototype.scale`, `decimal.prototype.toFixed`, `decimal.prototype.toString`, `decimal.prototype.toJSON`, `decimal.prototype.toNumber`, `decimal.prototype.toI64` (FR-004, FR-005)
- [x] T010 `crates/rtc-tests/std/num/decimal-values.ts` first, then `toJSON` and `decimal.parse`, the hooks that 026 and 036 use to map a `decimal` (FR-005)
- [x] T011 `crates/rtc-lower/src/num_intrinsics.rs`: native lowering of the integer operations, with the code of `checkedAdd` in `crates/rtc-codegen-cranelift/tests/native_integers.rs` (FR-003, SC-003)
- [ ] T012 use of every function in `comptime` and island code (FR-008)

## Phase 3: closing
- [x] T013 `specs/005-errors-and-exceptions/contracts/runtime-error-codes.md`: error codes registered in 005's table (FR-007)
- [ ] T014 coverage of `std/num/` at 95 % on both targets and builds (SC-001, SC-002)
- [ ] T015 [US1] `std/num/decimal.ts`: `decimal.prototype.format` with the `Intl.NumberFormat` of 019 (FR-004)
