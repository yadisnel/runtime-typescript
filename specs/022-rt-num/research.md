# Research: 022 `rt:num`

## R1. 128-bit decimal

- Decision: a 96-bit coefficient and a scale, as in .NET's `System.Decimal`.
- Reason: 28 digits cover money and rates; fixed size keeps it unboxed.

## R2. The cases that check `decimal`

- Decision: `crates/rt-abi/tests/data/decimal.py` writes random operations with the results of exact fractions.
- Reason: the General Decimal Arithmetic cases of IBM have no license to copy them, so the repository does not have
  them.
