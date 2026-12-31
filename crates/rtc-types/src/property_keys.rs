//! The keys of an object type whose literal type is not the text of their name: numbers and members of enums. `keyof`
//! gives `0` for `{ 0: string }` and `"0"` for `{ "0": string }`, whose property has the same name.

use rtc_swc::ast::{Expr, Lit, Prop, PropName};
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::intern::{Interner, Property, Type, TypeId, well_known};
use crate::type_ops::KEYOF;

impl Interner {
    /// The literal type of the key of `property`.
    pub(crate) fn key_of(&mut self, property: &Property) -> TypeId {
        property.key.unwrap_or_else(|| self.intern(Type::StringLiteral(property.name.clone())))
    }

    /// `key` where it is the literal type of a key that is not a text.
    pub(crate) fn key_beside_text(&self, key: TypeId) -> Option<TypeId> {
        matches!(self.get(key), Type::NumberLiteral(_) | Type::EnumMember { .. }).then_some(key)
    }

    /// The property that the literal type `key` names, with a value of type `ty`.
    pub(crate) fn property_at(&self, key: TypeId, ty: TypeId) -> Option<Property> {
        let name = self.literal_name(key)?;
        Some(Property { key: self.key_beside_text(key), ..Property::new(name, ty) })
    }
}

impl Checker {
    /// The literal type of the key that `key` writes in a class or an object literal, where it is not a text.
    pub(crate) fn property_key(&mut self, key: &PropName) -> Option<TypeId> {
        match key {
            PropName::Num(number) => Some(self.types.intern(Type::NumberLiteral(number.value.to_bits()))),
            PropName::Computed(computed) => self.computed_key(&computed.expr),
            _ => None,
        }
    }

    /// The same for the member of an object literal.
    pub(crate) fn literal_member_key(&mut self, prop: &Prop) -> Option<TypeId> {
        match prop {
            Prop::KeyValue(pair) => self.property_key(&pair.key),
            Prop::Method(method) => self.property_key(&method.key),
            Prop::Getter(getter) => self.property_key(&getter.key),
            Prop::Setter(setter) => self.property_key(&setter.key),
            Prop::Shorthand(_) | Prop::Assign(_) => None,
        }
    }

    /// The same for the member of an interface or of a type literal; `computed` is one between brackets.
    pub(crate) fn signature_key(&mut self, key: &Expr, computed: bool) -> Option<TypeId> {
        if computed || matches!(key, Expr::Lit(Lit::Num(_))) { self.computed_key(key) } else { None }
    }

    fn computed_key(&mut self, key: &Expr) -> Option<TypeId> {
        let known = match key {
            Expr::Lit(Lit::Num(number)) => Some(self.types.intern(Type::NumberLiteral(number.value.to_bits()))),
            _ => self.constant_number(key).or_else(|| self.enum_key_type(key)),
        };
        let key = known.or_else(|| self.ir.type_of(self.file, key))?;
        self.types.key_beside_text(key)
    }

    /// Checks the element or the property `value` of a literal, whose type widens unless what is `wanted` keeps it: the
    /// keys of a type parameter keep a text and not a number, which is then no key.
    pub(crate) fn check_part(&mut self, value: &Expr, wanted: TypeId, at: Span) {
        let ty = self.check_against(value, wanted, at, false);
        let is_keys = |member: &TypeId| matches!(self.types.get(*member), Type::Utility { name, .. } if name == KEYOF);
        if !matches!(self.types.get(ty), Type::NumberLiteral(_)) || !self.types.members(wanted).iter().any(is_keys) {
            return;
        }
        if self.widens(value)
            && !self.context_keeps(wanted, ty)
            && self.assignable(ty, wanted)
            && !self.assignable(well_known::NUMBER, wanted)
        {
            self.report_not_fitting(well_known::NUMBER, wanted, at, false);
        }
    }

    /// The literal type of a constant without an annotation that holds a number.
    fn constant_number(&mut self, key: &Expr) -> Option<TypeId> {
        let Expr::Ident(ident) = key else { return None };
        let symbol = self.lookup(&ident.sym)?;
        let symbol = self.symbols[symbol].alias.unwrap_or(symbol);
        if !self.declared.widening_consts.contains(&symbol) {
            return None;
        }
        let Expr::Lit(Lit::Num(number)) = self.declared.const_values.get(&symbol)? else { return None };
        let bits = number.value.to_bits();
        Some(self.types.intern(Type::NumberLiteral(bits)))
    }
}
