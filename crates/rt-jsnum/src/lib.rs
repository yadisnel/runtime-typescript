//! Numbers and `BigInt` values as ECMAScript writes and reads them, copied from `teseladb-js` at `a89358192` with
//! their source's lint configuration (D-058): `number` holds `Number::toString`, `toString(radix)`, `toFixed`,
//! StringToNumber, `parseFloat`, `parseInt`, `ToInt32` and `ToUint32`; `bigint` holds integers of any size.

#![forbid(unsafe_code)]

pub mod bigint;
pub mod number;
