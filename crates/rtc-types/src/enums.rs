//! Enums (007 T017, FR-001): an enum is a type, the union of its members, and a value, an object of its members.
//! A member's type is nominal: it fits its value's primitive, and a numeric enum takes numbers, but a string literal
//! does not fit a string enum. A numeric enum's object reads a member's name by its value.

use rtc_swc::ast::{Expr, Lit, TsEnumDecl, TsEnumMemberId, UnaryOp};

use crate::binder::Checker;
use crate::intern::{Property, Type, TypeId, well_known};

impl Checker {
    /// The type of an enum: the union of its members' types; its object is recorded for the value.
    pub(crate) fn enum_type(&mut self, decl: &TsEnumDecl) -> TypeId {
        let id = self.enum_id(decl);
        let mut next = Some(0.0_f64);
        let mut members = Vec::new();
        let mut properties = Vec::new();
        for member in &decl.members {
            let name = match &member.id {
                TsEnumMemberId::Ident(ident) => ident.sym.to_string(),
                TsEnumMemberId::Str(s) => s.value.to_string_lossy().into_owned(),
            };
            let value = match member.init.as_deref() {
                None => next.map(|n| self.types.intern(Type::NumberLiteral(n.to_bits()))),
                Some(init) => self.constant_value(init),
            };
            next = value.and_then(|v| match self.types.get(v) {
                Type::NumberLiteral(bits) => Some(f64::from_bits(*bits) + 1.0),
                _ => None,
            });
            let value = value.unwrap_or(well_known::NUMBER);
            let member_type = self.types.intern(Type::EnumMember { enum_id: id, name: name.clone(), value });
            self.types.set_name(member_type, &format!("{}.{name}", decl.id.sym));
            members.push(member_type);
            properties.push(Property { readonly: true, ..Property::new(name, member_type) });
        }
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        let object = self.types.intern(Type::Object { properties, calls: Vec::new() });
        // An enum without members is not numeric: its object is `{}`, which other objects share.
        let numeric = !members.is_empty()
            && members
            .iter()
            .all(|m| matches!(self.types.get(*m), Type::EnumMember { value, .. } if !matches!(self.types.get(*value), Type::StringLiteral(_))));
        if numeric {
            self.numeric_enum_objects.insert(object);
        }
        self.enum_objects.insert(id, object);
        if decl.is_const {
            self.const_enum_names.insert(decl.id.span);
        }
        let ty = self.types.union(&members);
        self.types.set_name(ty, &decl.id.sym);
        ty
    }

    /// The index of an enum by the span of its name.
    fn enum_id(&mut self, decl: &TsEnumDecl) -> u32 {
        let next = u32::try_from(self.enum_ids.len()).expect("fewer enums than u32::MAX");
        *self.enum_ids.entry(decl.id.span).or_insert(next)
    }

    /// The object of an enum, its value.
    pub(crate) fn enum_object(&mut self, decl: &TsEnumDecl) -> TypeId {
        let id = self.enum_id(decl);
        self.enum_objects.get(&id).copied().unwrap_or(well_known::ERROR)
    }

    /// The constant value of a member's initializer: a number or a string literal, a negated number; `None` for a
    /// computed one.
    fn constant_value(&mut self, init: &Expr) -> Option<TypeId> {
        match init {
            Expr::Lit(Lit::Num(n)) => Some(self.types.intern(Type::NumberLiteral(n.value.to_bits()))),
            Expr::Lit(Lit::Str(s)) => {
                Some(self.types.intern(Type::StringLiteral(s.value.to_string_lossy().into_owned())))
            }
            Expr::Unary(unary) if unary.op == UnaryOp::Minus => match unary.arg.as_ref() {
                Expr::Lit(Lit::Num(n)) => Some(self.types.intern(Type::NumberLiteral((-n.value).to_bits()))),
                _ => None,
            },
            Expr::Paren(paren) => self.constant_value(&paren.expr),
            _ => None,
        }
    }
}
