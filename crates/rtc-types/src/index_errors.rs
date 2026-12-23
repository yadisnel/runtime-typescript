//! Values that are no keys (007 FR-001): an index of an access (TS2538, TS2536), a computed name (TS2464), a `bigint`
//! literal as a name (TS1539) and the left operand of `in` (TS2322).

use rtc_swc::ast::{Expr, Lit, Prop, PropName};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Type, TypeId, well_known};

impl Checker {
    /// Whether a value of type `ty`, which is no union, names a property: a text, a number, a symbol, or something that
    /// is not known yet.
    fn is_key(&self, ty: TypeId) -> bool {
        self.types.conjuncts(ty).into_iter().any(|part| {
            matches!(
                self.types.get(part),
                Type::Error
                    | Type::Never
                    | Type::Utility { .. }
                    | Type::String
                    | Type::Template { .. }
                    | Type::StringLiteral(_)
                    | Type::Number
                    | Type::Native(_)
                    | Type::NumberLiteral(_)
                    | Type::Symbol
                    | Type::EnumMember { .. }
            )
        })
    }

    /// Whether every value of type `ty` names a property; a type parameter names what its constraint names.
    fn names_properties(&mut self, ty: TypeId) -> bool {
        self.compared_members(ty).into_iter().all(|member| self.is_key(member))
    }

    /// Whether `object[written]` has an index of type `index` that is no key, which is reported: TS2538 for each type
    /// of it that names nothing, and TS2536 at the whole `access` when a type parameter may be one.
    pub(crate) fn misuses_index(&mut self, object: TypeId, index: TypeId, written: &Expr, access: Span) -> bool {
        let at = written.span();
        if self.types.mentions_param(index) || self.types.waits(index) {
            let is_known =
                object != well_known::ERROR && !self.types.mentions_param(object) && !self.types.waits(object);
            if !is_known || self.names_properties(index) {
                return false;
            }
            let (index, object) = (self.types.display(index), self.types.display(object));
            self.report_official(2536, access, format!("Type '{index}' cannot be used to index type '{object}'."));
            return true;
        }
        let members = self.types.members(index);
        let wrong: Vec<TypeId> = members.iter().copied().filter(|member| !self.is_key(*member)).collect();
        for member in &wrong {
            let shown = match self.types.get(*member) {
                Type::BigIntLiteral(_) if matches!(written, Expr::Lit(Lit::BigInt(_))) => vec!["bigint".to_owned()],
                Type::Boolean if members.len() > 1 => vec!["false".to_owned(), "true".to_owned()],
                _ => vec![self.types.display(*member)],
            };
            for shown in shown {
                self.report_no_index(&shown, at);
            }
        }
        !wrong.is_empty()
    }

    /// TS2538 at an index of the type that `shown` writes.
    pub(crate) fn report_no_index(&mut self, shown: &str, at: Span) {
        self.report_official(2538, at, format!("Type '{shown}' cannot be used as an index type."));
    }

    /// TS2464 for a computed member name whose type is not a string, a number or a symbol.
    pub(crate) fn check_index_name(&mut self, ty: TypeId, at: Span) {
        if !self.names_properties(ty) {
            let message = "A computed property name must be of type 'string', 'number', 'symbol', or 'any'.";
            self.report_official(2464, at, message.to_owned());
        }
    }

    /// Checks the name of `prop`, already typed, in an object literal.
    pub(crate) fn check_literal_name(&mut self, prop: &Prop) {
        let key = match prop {
            Prop::KeyValue(pair) => &pair.key,
            Prop::Method(method) => &method.key,
            Prop::Getter(getter) => &getter.key,
            Prop::Setter(setter) => &setter.key,
            Prop::Shorthand(_) | Prop::Assign(_) => return,
        };
        match key {
            PropName::Computed(computed) => {
                if let Some(ty) = self.ir.type_of(self.file, &computed.expr) {
                    self.check_index_name(ty, computed.span);
                }
            }
            PropName::BigInt(name) if matches!(prop, Prop::KeyValue(_)) => self.report_big_name(name.span),
            _ => {}
        }
    }

    /// TS1539 for a property or a field that a `bigint` literal names. The official compiler lets a method have one.
    pub(crate) fn report_big_name(&mut self, at: Span) {
        self.report_official(1539, at, "A 'bigint' literal cannot be used as a property name.".to_owned());
    }

    /// The left operand of `in`, of type `ty`, which must be a key.
    pub(crate) fn check_in_key(&mut self, operand: &Expr, ty: TypeId) {
        let ty = self.defined(operand, ty);
        if !self.names_properties(ty) {
            let wide = self.types.widen(ty);
            let shown = self.types.display(wide);
            let message = format!("Type '{shown}' is not assignable to type 'string | number | symbol'.");
            self.report(codes::NOT_ASSIGNABLE, operand.span(), message);
        }
    }
}
