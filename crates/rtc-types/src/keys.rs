//! Reads and writes `object[key]` of an object with declared fields (003 FR-004, 007 FR-001): a key of literal types
//! names fields, and one the object lacks is TS7053; a key known only when the program runs is `strict::dynamic-key`,
//! the official TS7053 too.

use rtc_swc::ast::Expr;
use rtc_swc::common::Span;

use crate::binder::{Checker, offset};
use crate::codes;
use crate::intern::{Type, TypeId, well_known};

/// The number the official compiler gives a key its object's type does not have.
const NO_INDEX: u32 = 7053;

impl Checker {
    /// The type of `object[key]` when `object` has declared fields and `key` is made of literals or is a string, a
    /// number or a symbol; `None` for any other pair, which other rules look at.
    pub(crate) fn keyed(&mut self, object: TypeId, key: TypeId, written: &Expr, at: Span) -> Option<TypeId> {
        let expanded = self.types.expand(object);
        let Type::Object { properties, calls } = self.types.get(expanded) else { return None };
        // An object without fields may come from a type with an index signature, reported where it is written.
        // A function takes properties assigned to it, which the checker does not follow.
        let no_fields = properties.iter().all(|p| p.name == crate::library::CLASS);
        if no_fields || !calls.is_empty() || self.numeric_enum_objects.contains(&expanded) {
            return None;
        }
        // An element of an array the type extends, or one an index signature gives.
        let names = self.literal_keys(key);
        if !names.iter().any(|name| self.own_property(expanded, name).is_some())
            && let Some(element) = self.index_element(expanded, key).filter(|_| key != well_known::SYMBOL)
        {
            return Some(element);
        }
        // A well-known symbol, or a constant that holds a symbol of its own, names a member too.
        if key == well_known::SYMBOL
            && let Some(name) = self.symbol_key_name(written)
            && let Some(ty) = self.property(expanded, &name)
        {
            return Some(ty);
        }
        if names.is_empty() {
            let open = matches!(self.types.get(key), Type::String | Type::Number | Type::Symbol);
            if open {
                self.report_dynamic_key(object, key, at);
            }
            return open.then_some(well_known::ERROR);
        }
        if names.len() < self.types.members(key).len() {
            return None;
        }
        let mut found = Vec::new();
        for name in names {
            let Some(ty) = self.property(expanded, &name) else {
                let shown = self.types.display(object);
                let message = format!(
                    "Element implicitly has an 'any' type because expression of type '\"{name}\"' can't be used to index type '{shown}'."
                );
                self.report_numbered(codes::IMPLICIT_ANY, NO_INDEX, at, message);
                return Some(well_known::ERROR);
            };
            found.push(ty);
        }
        Some(self.types.union(&found))
    }

    fn report_dynamic_key(&mut self, object: TypeId, key: TypeId, at: Span) {
        let (object, key) = (self.types.display(object), self.types.display(key));
        self.diagnostics.push(crate::Diagnostic {
            code: codes::DYNAMIC_KEY,
            file: self.file,
            start: offset(at.lo),
            end: offset(at.hi),
            message: "dynamic key access on an object".to_owned(),
            label: format!("the type '{object}' has no fixed shape for a key of type '{key}'"),
            official: NO_INDEX,
        });
    }
}
