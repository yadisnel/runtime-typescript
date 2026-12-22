//! `E[n]`: the name of the member of an enum with a value. The other uses of an enum are those of a constant with an
//! object, which is what `rtc_types::enum_objects` makes of its declaration.

use rtc_ir::inst::FloatCond;
use rtc_ir::{Type, Value};
use rtc_swc::ast::{MemberExpr, MemberProp};
use rtc_swc::common::Span;
use rtc_types::intern::{Type as Checked, TypeId};

use crate::assign::Reference;
use crate::context::{FunctionCx, Lower};

impl FunctionCx<'_, '_> {
    /// The place of `object[n]` when `object` is that of an enum and `n` a number.
    pub fn enum_name(&mut self, member: &MemberExpr, object: Value) -> Lower<Option<Reference>> {
        let MemberProp::Computed(computed) = &member.prop else { return Ok(None) };
        let holder = self.checked(&member.obj)?;
        let key = self.checked(&computed.expr)?;
        if self.cx.program().enum_of(holder).is_none() || self.cx.value_type(key, computed.span)? != Type::F64 {
            return Ok(None);
        }
        let at = self.expr(&computed.expr)?;
        Ok(Some(Reference::EnumName { object, holder, at }))
    }

    /// The name of the member of the enum with an object of type `holder` whose value is `at`: the last one with it.
    pub fn read_enum_name(&mut self, object: Value, holder: TypeId, at: Value, span: Span) -> Lower<Value> {
        let members = self.cx.program().enum_of(holder).map(|e| e.members.clone()).unwrap_or_default();
        let ty = self.cx.union(&[Type::Str, Type::Undefined]);
        let (join, out) = self.join(ty.clone());
        for (name, member) in members.iter().rev() {
            if self.cx.value_type(*member, span)? != Type::F64 {
                continue;
            }
            let value = match self.constant(*member) {
                // `E[NaN]` finds the member whose value is not a number, which no comparison does.
                Some(value) if value.is_nan() => return self.fail(span, "the names of an enum with a `NaN`"),
                Some(value) => self.number(value),
                None => self.read_property(object, &[holder], name, span)?,
            };
            let (found, next) = (self.body.block(), self.body.block());
            let equal = self.float(FloatCond::Eq, value, at);
            self.body.branch(equal, found, next);
            self.body.go_to(found);
            let name = self.string(name);
            self.keep(name, &ty, join, span)?;
            self.body.go_to(next);
        }
        let undefined = self.undefined();
        self.keep(undefined, &ty, join, span)?;
        self.body.go_to(join);
        Ok(out)
    }

    /// The number that the enum member of type `member` always is.
    fn constant(&self, member: TypeId) -> Option<f64> {
        let types = self.cx.shared.types.borrow();
        let Checked::EnumMember { value, .. } = types.get(member) else { return None };
        match types.get(*value) {
            Checked::NumberLiteral(bits) => Some(f64::from_bits(*bits)),
            _ => None,
        }
    }
}
