# Specification 022: `rt:num`

**Branch**: `022-rt-num` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M1 · **Source**: design document section 3.2 and the `rt:num` row of 12.1; decisions D-016.

## Summary

`rt:num` gives the numeric types their values: explicit conversions (`i32(x)` truncates, `f64(n)` widens), the
limits of each type, strict parsing, the integer operations JavaScript has no operator for (integer division,
checked, wrapping and saturating arithmetic, bit counting and rotation), `decimal` for money, and helpers for `bigint`.
The type names themselves are global (D-017); this module exports the value side under the same names.

## User stories

### Story 1: explicit conversions (P1)

As a developer, I want `i32(x)` and its relatives to convert with clear rules and fail loudly out of range, so that no value changes silently.

Independent test: the conversion table of `contracts/api-rt-num.md` row by row, in development and release builds.

Acceptance scenarios:

1. Given `i32(3.9)`, when evaluated, then the result is `3`; `i32(-3.9)` is `-3`.
2. Given `u8(300)`, when evaluated, then `RangeError` `ERR_INT_RANGE` is thrown; `u8.wrapping(300)` is `44`; `u8.saturating(300)` is `255`.

### Story 2: money without floats (P1)

As a developer of a shop, I want `decimal` to add, multiply and round prices with no rounding error.

Independent test: the operations of `crates/rt-abi/tests/data/decimal.tsv`, whose results are computed with exact
fractions, and `crates/rtc-tests/std/num/decimal-values.ts`.

Acceptance scenarios:

1. Given `decimal.from("0.1").add(decimal.from("0.2"))`, when printed, then it is `0.3`.
2. Given `decimal.from("2.675").round(2)`, then it is `2.68`, because
   the decimal value is exact and `half-even` rounds `2.675` to `2.68`.

## Requirements

### Functional requirements

- **FR-001**: The conversion functions `i32`, `i64`, `u8`, `u32`, `u64`, `f32` and `f64` convert with the rules of the contract and throw `ERR_INT_RANGE` or `ERR_NOT_FINITE` with the value in the message.
- **FR-002**: Each integer type has `wrapping`, `saturating`, `MIN`, `MAX`, `parse` and `tryParse` with the contract's behaviour.
- **FR-003**: The integer operations `idiv`, `irem`, `imod`, the checked, wrapping and saturating families, the bit functions, `abs` and `clamp` compile to native instructions for each type.
- **FR-004**: `decimal` is a 128-bit decimal value (010 FR-013) with exact `add`, `sub`, `mul`, `rem`, rounding `div`, the seven rounding modes, comparisons and conversions of the contract.
- **FR-005**: `decimal` serializes to JSON as a string and parses from a JSON string or number in `rt:json` (026); `rt:sql` maps it to `NUMERIC` and `DECIMAL` columns (036).
- **FR-006**: The `bigint` helpers `bigintModPow`, `bigintGcd`, `bigintSqrt`, `bigintBitLength`, `bigintToBytes` and `bigintFromBytes` work on any size.
- **FR-007**: Errors use the codes `ERR_INT_RANGE`, `ERR_NOT_FINITE`, `ERR_DIV_ZERO`, `ERR_NUM_PARSE` and `ERR_DECIMAL_RANGE`, registered in 005's table.
- **FR-008**: Every function of the module is pure and usable in `comptime` (015) and in island code, where integers lower per 009 FR-017.

### Success criteria

- **SC-001**: Every symbol of `contracts/api-rt-num.md` has tests of its normal, boundary and error cases on both targets and builds.
- **SC-002**: Decimal arithmetic agrees with exact fractions rounded to the scale of the result, for every operation and
  rounding mode.
- **SC-003**: `checkedAdd` on `i64` compiles to an add, and a test of its result for `null` to a branch on the overflow flag, checked in
  the code of both targets.

## Edge cases

- `i64("9223372036854775808")` (one beyond the maximum): `ERR_INT_RANGE`.
- `decimal` division by zero: `RangeError` `ERR_DIV_ZERO`.
- `-0` converted to `decimal`: `0`.
