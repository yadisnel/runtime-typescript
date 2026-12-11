# Research: 022 `rt:num`

## R1. 128-bit decimal

- Decision: a 96-bit coefficient and a scale, as in .NET's `System.Decimal`.
- Reason: 28 digits cover money and rates; fixed size keeps it unboxed.
