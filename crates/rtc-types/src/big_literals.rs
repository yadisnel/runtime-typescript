//! The literal types of `bigint` (004 FR-017, 007 FR-001).

use rtc_swc::ast::BigInt;

use crate::intern::{Interner, Type, TypeId};

impl Interner {
    /// The type of the literal `written`, whatever base it is written in, with a `-` before it when `negated`. There is
    /// one zero: `-0n` is `0n`.
    pub(crate) fn big_literal(&mut self, written: &BigInt, negated: bool) -> TypeId {
        let digits = written.value.to_string();
        let digits = if negated && digits != "0" { format!("-{digits}") } else { digits };
        self.intern(Type::BigIntLiteral(digits))
    }
}
