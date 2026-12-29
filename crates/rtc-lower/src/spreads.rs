//! The objects that take the fields of others: `{ ...source }` and the rest of an object pattern.

use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::shapes::GETTER;
use rtc_analysis::validated::is_primitive;
use rtc_ir::{Type, Value};
use rtc_swc::ast::{Expr, ObjectLit, Prop, PropOrSpread, RestPat};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Place, TypeId};

use crate::context::{FunctionCx, Lower};
use crate::objects::Building;

impl FunctionCx<'_, '_> {
    /// Copies to the object the fields it has in common with `source`.
    fn copy(&mut self, building: &Building, source: Value, receivers: &[TypeId], span: Span) -> Lower<()> {
        for (name, ..) in &building.fields {
            let properties = self.cx.properties(receivers, name);
            if !properties.is_empty() && properties.iter().all(|p| p.place == Place::SetOnly) {
                let undefined = self.undefined();
                self.put(building, name, undefined, span)?;
                continue;
            }
            // A method is not a field of its object, so there is nothing to copy.
            if properties.is_empty()
                || self
                    .cx
                    .shapes()
                    .places(&self.cx.shared.types.borrow(), receivers, &[name, &format!("{GETTER}{name}")])
                    .0
                    .is_empty()
            {
                continue;
            }
            self.when_present(source, (receivers, name, span), |f, value| {
                let value = f.of_property(value, receivers, name, span)?;
                f.put(building, name, value, span)
            })?;
        }
        Ok(())
    }

    /// `value`, held by an object that the program may give as one of the types `receivers`, as the type of their property
    /// `name`: an object made with another type for it is of none of them, as in `read_field`.
    fn of_property(&mut self, value: Value, receivers: &[TypeId], name: &str, span: Span) -> Lower<Value> {
        let Some(ty) = self.property_type(receivers, name, span)? else { return Ok(value) };
        let held = self.ty(value);
        let members = self.cx.members(&held);
        let fitting = members.iter().filter(|member| self.cx.fits(member, &ty)).count();
        if fitting == 0 || fitting == members.len() {
            return Ok(value);
        }
        // The value is there, so it is the `undefined` of an absence only when the object holds one.
        let is_held = |member: &Type| *member != Type::Undefined || members.contains(member);
        let kept: Vec<Type> = self.cx.members(&ty).into_iter().filter(is_held).collect();
        let ty = self.cx.union(&kept);
        self.convert(value, &ty, span)
    }

    /// What the rest of an object pattern gives: a new object with the fields the pattern does not name.
    pub fn object_rest(&mut self, source: Value, receivers: &[TypeId], rest: &RestPat) -> Lower<Value> {
        let building = self.build(self.made_by_rest(rest), (AllocationKind::Object, rest.span))?;
        self.copy(&building, source, receivers, rest.span)?;
        Ok(self.cast(building.object, &Type::Ptr))
    }

    /// Copies the fields of `source` where it is an object: `null`, `undefined`, a boolean and a number have none.
    fn spread(&mut self, building: &Building, source: Value, receivers: &[TypeId], span: Span) -> Lower<()> {
        match self.ty(source) {
            Type::Ptr => self.copy(building, source, receivers, span),
            Type::Null | Type::Undefined | Type::I1 | Type::F64 => Ok(()),
            Type::Union(_) => {
                self.per_member(source, &Type::Undefined, |f, inner, _| {
                    f.spread(building, inner, receivers, span)?;
                    Ok(Some(f.undefined()))
                })?;
                Ok(())
            }
            ty => self.fail(span, format!("a spread of a value of type {ty}")),
        }
    }

    /// The object that `literal`, the expression `expr`, makes.
    pub fn object_literal(&mut self, expr: &Expr, literal: &ObjectLit) -> Lower<Value> {
        let building = self.build(self.made_by_literal(expr, literal), (AllocationKind::Object, literal.span))?;
        for (position, prop) in literal.props.iter().enumerate() {
            match prop {
                PropOrSpread::Spread(spread) => {
                    let ty = self.checked(&spread.expr)?;
                    let mut receivers = self.cx.type_members(ty);
                    receivers.retain(|ty| !is_primitive(&self.cx.shared.types.borrow(), *ty));
                    let source = self.expr(&spread.expr)?;
                    if self.may_replace_accessor(&literal.props[..position], &receivers)? {
                        return self.fail(spread.expr.span(), "a spread that may replace an accessor");
                    }
                    self.spread(&building, source, &receivers, spread.expr.span())?;
                }
                PropOrSpread::Prop(prop) => self.property(&building, prop)?,
            }
        }
        Ok(self.cast(building.object, &Type::Ptr))
    }

    /// Whether an object of one of the types `receivers` has an optional property that one of `before` is an accessor of.
    fn may_replace_accessor(&mut self, before: &[PropOrSpread], receivers: &[TypeId]) -> Lower<bool> {
        for prop in before {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let key = match prop.as_ref() {
                Prop::Getter(getter) => &getter.key,
                Prop::Setter(setter) => &setter.key,
                _ => continue,
            };
            let name = self.key_of(key)?;
            if self.cx.properties(receivers, &name).iter().any(|p| p.optional) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
