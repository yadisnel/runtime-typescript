# Tasks: 022 `rt:num`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/num/tests/conversions.test.ts`: every conversion and limit with boundary and error cases; fail first (FR-001, FR-002, FR-007)
- [ ] T002 [US2] `std/num/tests/decimal/`: adapted General Decimal Arithmetic cases; fail first (FR-004)

## Phase 2: the module
- [ ] T003 [US1] `std/num/mod.ts`: `i32`, `i64`, `u8`, `u32`, `u64`, `f32`, `f64`, `i32.wrapping`, `i32.saturating`, `i32.MIN`, `i32.MAX`, `i32.parse`, `i32.tryParse`, `i64.wrapping` (FR-001, FR-002)
- [ ] T004 [US1] `std/num/mod.ts`: `i64.saturating`, `i64.MIN`, `i64.MAX`, `i64.parse`, `i64.tryParse`, `u8.wrapping`, `u8.saturating`, `u8.MIN`, `u8.MAX`, `u8.parse`, `u8.tryParse`, `u32.wrapping`, `u32.saturating`, `u32.MIN` (FR-002)
- [ ] T005 [US1] `std/num/mod.ts`: `u32.MAX`, `u32.parse`, `u32.tryParse`, `u64.wrapping`, `u64.saturating`, `u64.MIN`, `u64.MAX`, `u64.parse`, `u64.tryParse`, `idiv`, `irem`, `imod`, `checkedAdd`, `checkedSub` (FR-002, FR-003)
- [ ] T006 [US1] `std/num/mod.ts`: `checkedMul`, `wrappingAdd`, `wrappingSub`, `wrappingMul`, `saturatingAdd`, `saturatingSub`, `saturatingMul`, `popcount`, `leadingZeros`, `trailingZeros`, `rotateLeft`, `rotateRight`, `byteSwap`, `isPowerOfTwo` (FR-003)
- [ ] T007 [US1] `std/num/mod.ts`: `abs`, `clamp`, `bigintModPow`, `bigintGcd`, `bigintSqrt`, `bigintBitLength`, `bigintToBytes`, `bigintFromBytes`, `decimal`, `decimal.from`, `decimal.fromNumber`, `decimal.parse`, `decimal.tryParse`, `decimal.ZERO` (FR-003, FR-004, FR-006)
- [ ] T008 [US1] `std/num/mod.ts`: `decimal.ONE`, `decimal.prototype.add`, `decimal.prototype.sub`, `decimal.prototype.mul`, `decimal.prototype.div`, `decimal.prototype.rem`, `decimal.prototype.neg`, `decimal.prototype.abs`, `decimal.prototype.round`, `decimal.prototype.compare`, `decimal.prototype.equals`, `decimal.prototype.lt`, `decimal.prototype.lte`, `decimal.prototype.gt` (FR-004)
- [ ] T009 [US1] `std/num/mod.ts`: `decimal.prototype.gte`, `decimal.prototype.isZero`, `decimal.prototype.sign`, `decimal.prototype.scale`, `decimal.prototype.toFixed`, `decimal.prototype.toString`, `decimal.prototype.toJSON`, `decimal.prototype.toNumber`, `decimal.prototype.toI64`, `decimal.prototype.format` (FR-004, FR-005)
- [ ] T010 `std/num/tests/decimal_json.test.ts` first, then the `decimal` JSON and SQL mapping hooks used by 026 and 036 (FR-005)
- [ ] T011 `crates/rtc-lower/src/num_intrinsics.rs`: native lowering of the integer operations with a generated-code test of `checkedAdd` (FR-003, SC-003)
- [ ] T012 use of every function in `comptime` and island code (FR-008)

## Phase 3: closing
- [ ] T013 `specs/005-errors-and-exceptions/contracts/runtime-error-codes.md`: error codes registered in 005's table (FR-007)
- [ ] T014 coverage of `std/num/` at 95 % on both targets and builds (SC-001, SC-002)
