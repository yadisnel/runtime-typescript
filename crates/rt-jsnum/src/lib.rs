//! Numbers and `BigInt` values as ECMAScript writes and reads them: `number` holds `Number::toString`, `toString(radix)`, `toFixed`,
//! StringToNumber, `parseFloat`, `parseInt`, `ToInt32` and `ToUint32`; `bigint` holds integers of any size.

#![forbid(unsafe_code)]

pub mod bigint;
pub mod number;
mod places;
