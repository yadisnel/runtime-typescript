# Data model: 004 Numbers and strings

See `contracts/string-representation.md` for the string layout and `contracts/numeric-semantics.md` for the numeric
types. Integer-inferred `number` variables have no data representation of their own: they are `i64` registers that
convert to `f64` when they flow into an `f64` position.
