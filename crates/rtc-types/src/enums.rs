//! Enums: an enum is a type, the union of its members, and a value, an object of its members.
//! A member's type is nominal: it fits its value's primitive, and a numeric enum takes numbers, but a string literal
//! does not fit a string enum. A numeric enum's object reads a member's name by its value.

use rtc_swc::ast::{Expr, Ident, Lit, MemberExpr, MemberProp, TsEnumDecl, TsEnumMemberId};

use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::enum_constants::{Constant, Earlier};
use crate::enum_objects::EnumIr;
use crate::intern::{Property, Type, TypeId, well_known};
use crate::type_order::Declared;

/// The enum whose initializers are being checked: a member is read by its bare name there, and one not yet
/// initialized (the member itself or a later one) is TS2565.
#[derive(Clone, Debug)]
pub(crate) struct EnumInit {
    name: String,
    members: Vec<String>,
    /// The members of the other declarations of the enum, read by their bare names too.
    merged: Vec<String>,
    /// Those of the declarations after this one.
    later: Vec<String>,
    current: usize,
}

/// A member's name as written.
pub(crate) fn member_name(id: &TsEnumMemberId) -> String {
    match id {
        TsEnumMemberId::Ident(ident) => ident.sym.to_string(),
        TsEnumMemberId::Str(s) => s.value.to_string_lossy().into_owned(),
    }
}

impl Checker {
    /// Checks the initializers of an enum, each with the members before it in reach.
    /// A member without one after a computed member is TS1061.
    pub(crate) fn check_enum_initializers(&mut self, decl: &TsEnumDecl) {
        let members: Vec<String> = decl.members.iter().map(|m| member_name(&m.id)).collect();
        let names = |group: Vec<TsEnumDecl>| -> Vec<String> {
            group.into_iter().flat_map(|d| d.members).map(|m| member_name(&m.id)).collect()
        };
        let mut others = self.enum_group(decl);
        others.retain(|other| other.id.span != decl.id.span);
        let merged = names(others.clone());
        others.retain(|other| other.id.span.lo > decl.id.span.lo);
        let later = names(others);
        let outer = self.declared.enum_init.take();
        let mut earlier: Vec<(String, Option<Constant>)> = Vec::new();
        let mut next = Some(0.0_f64);
        self.check_duplicate_enum_members(decl, &members);
        for (current, member) in decl.members.iter().enumerate() {
            let value = if let Some(init) = member.init.as_deref() {
                let name = decl.id.sym.to_string();
                self.declared.enum_init = Some(EnumInit {
                    name,
                    members: members.clone(),
                    merged: merged.clone(),
                    later: later.clone(),
                    current,
                });
                let ty = self.check_expr(init, None);
                self.check_long_shift(init);
                let value = self.enum_constant(init, Earlier { of: &decl.id.sym, members: &earlier }, 0);
                if value.is_none() {
                    self.check_computed_member(init, ty, decl.is_const);
                }
                value
            } else {
                if next.is_none() {
                    let message = "Enum member must have initializer.".to_owned();
                    self.report_official(1061, member.id.span(), message);
                }
                next.map(Constant::Number)
            };
            next = match &value {
                Some(Constant::Number(n)) => Some(n + 1.0),
                _ => None,
            };
            earlier.push((members[current].clone(), value));
        }
        self.declared.enum_init = outer;
    }

    /// TS2300 at each member of an enum whose name another member has.
    fn check_duplicate_enum_members(&mut self, decl: &TsEnumDecl, members: &[String]) {
        for (i, member) in decl.members.iter().enumerate() {
            if members.iter().filter(|m| **m == members[i]).count() > 1 {
                let message = format!("Duplicate identifier '{}'.", members[i]);
                self.report_official(2300, member.id.span(), message);
            }
        }
    }

    /// A bare name inside an enum's initializer that names one of its members: that member's type, and TS2565 when
    /// it has no value yet.
    pub(crate) fn enum_member_read(&mut self, ident: &Ident) -> Option<TypeId> {
        let init = self.declared.enum_init.as_ref()?;
        let position = init.members.iter().position(|m| *m == *ident.sym);
        if position.is_none() && !init.merged.iter().any(|m| *m == *ident.sym) {
            return None;
        }
        let (enum_name, current) = (init.name.clone(), init.current);
        if let Some(position) = position {
            self.report_early_member(&ident.sym, position, current, ident.span);
        }
        let object = self.lookup(&enum_name).map_or(well_known::ERROR, |index| self.symbols[index].ty);
        Some(self.property(object, &ident.sym).unwrap_or(well_known::ERROR))
    }

    /// TS1308 for an `await` in the initializer of an enum, which is evaluated outside the function around it.
    pub(crate) fn check_enum_await(&mut self, at: rtc_swc::common::Span) {
        if self.declared.enum_init.is_some() && !self.returns.is_empty() {
            let message =
                "'await' expressions are only allowed within async functions and at the top levels of modules.";
            self.report_official(1308, at, message.to_owned());
        }
    }

    /// `E.B` or `E["B"]` inside the initializers of enum `E`, before `B` has a value: TS2565.
    pub(crate) fn check_enum_self_read(&mut self, member: &MemberExpr) {
        let Some(init) = &self.declared.enum_init else { return };
        let Expr::Ident(object) = &*member.obj else { return };
        if *object.sym != *init.name {
            return;
        }
        let name = match &member.prop {
            MemberProp::Ident(name) => name.sym.to_string(),
            MemberProp::Computed(computed) => match &*computed.expr {
                Expr::Lit(Lit::Str(s)) => s.value.to_string_lossy().into_owned(),
                _ => return,
            },
            MemberProp::PrivateName(_) => return,
        };
        let current = init.current;
        let after = init.later.contains(&name).then_some(usize::MAX);
        if let Some(position) = init.members.iter().position(|m| *m == name).or(after) {
            self.report_early_member(&name, position, current, member.span);
        }
    }

    /// A read of member `name` at `position` from the initializer of the member at `current`: of itself, TS2565;
    /// of a later member, TS2651.
    fn report_early_member(&mut self, name: &str, position: usize, current: usize, span: rtc_swc::common::Span) {
        if position == current {
            self.report_official(2565, span, format!("Property '{name}' is used before being assigned."));
        } else if position > current {
            let message = "A member initializer in a enum declaration cannot reference members declared after it, including members defined in other enums.";
            self.report_official(2651, span, message.to_owned());
        }
    }

    /// The type of an enum: the union of its members' types; its object is recorded for the value.
    pub(crate) fn enum_type(&mut self, decl: &TsEnumDecl) -> TypeId {
        let id = self.enum_id(decl);
        let mut next = Some(0.0_f64);
        let mut members = Vec::new();
        let mut properties: Vec<Property> = Vec::new();
        let group = self.enum_group(decl);
        let mut constants: Vec<(String, Option<Constant>)> = Vec::new();
        for (at, member) in group.iter().flat_map(|d| d.members.iter().enumerate()) {
            // Each declaration counts its members from zero.
            if at == 0 {
                next = Some(0.0);
            }
            let name = member_name(&member.id);
            let constant = match member.init.as_deref() {
                None => next.map(Constant::Number),
                Some(init) => self.enum_constant(init, Earlier { of: &decl.id.sym, members: &constants }, 0),
            };
            next = match &constant {
                Some(Constant::Number(n)) => Some(n + 1.0),
                _ => None,
            };
            let value = match &constant {
                Some(Constant::Number(n)) => self.types.intern(Type::NumberLiteral(n.to_bits())),
                Some(Constant::Text(text)) => self.types.intern(Type::StringLiteral(text.clone())),
                None => well_known::NUMBER,
            };
            constants.push((name.clone(), constant));
            let member_type = self.types.intern(Type::EnumMember { enum_id: id, name: name.clone(), value });
            self.types.set_name(member_type, &format!("{}.{name}", decl.id.sym));
            members.push(member_type);
            properties.retain(|p| p.name != name);
            properties.push(Property { readonly: true, ..Property::new(name, member_type) });
        }
        let object = self.types.object(properties, Vec::new());
        // One member that is a number makes the object read names by number.
        let numeric = members
            .iter()
            .any(|m| matches!(self.types.get(*m), Type::EnumMember { value, .. } if !matches!(self.types.get(*value), Type::StringLiteral(_))));
        if numeric {
            self.numeric_enum_objects.insert(object);
        }
        self.enum_objects.insert(id, object);
        let names = constants.into_iter().map(|(name, _)| name).zip(members.iter().copied()).collect();
        let decls = group.iter().map(|d| d.id.span).collect();
        self.enum_irs.insert(id, EnumIr { file: self.file, decls, object, members: names });
        if decl.is_const {
            self.const_enum_names.insert((self.file, decl.id.span));
        }
        let ty = self.types.union_in_order(&members);
        self.types.set_name(ty, &decl.id.sym);
        ty
    }

    /// The type of enum `id`: any of its members.
    pub(crate) fn enum_with(&mut self, id: u32) -> Option<TypeId> {
        let members: Vec<TypeId> = self.enum_irs.get(&id)?.members.iter().map(|(_, ty)| *ty).collect();
        Some(self.types.union_in_order(&members))
    }

    /// The index of an enum by the span of its name.
    fn enum_id(&mut self, decl: &TsEnumDecl) -> u32 {
        let next = u32::try_from(self.enum_ids.len()).expect("fewer enums than u32::MAX");
        let id = *self.enum_ids.entry((self.file, decl.id.span)).or_insert(next);
        if id == next {
            self.place_declared(Declared::Enum(id), &decl.id.sym, (self.file, decl.id.span.lo));
        }
        id
    }

    /// The object of an enum, its value.
    pub(crate) fn enum_object(&mut self, decl: &TsEnumDecl) -> TypeId {
        let id = self.enum_id(decl);
        self.enum_objects.get(&id).copied().unwrap_or(well_known::ERROR)
    }
}
