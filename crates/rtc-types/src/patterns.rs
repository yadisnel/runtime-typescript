//! Destructuring (007 T005): the names a pattern binds and the type each takes from the value destructured.

use rtc_swc::ast::{Expr, ObjectPatProp, Pat};
use rtc_swc::common::Span;

use rtc_swc::common::Spanned;

use crate::binder::{Checker, SymbolKind};
use crate::codes;
use crate::intern::{Property, Type, TypeId, well_known};

/// The names `pat` binds, with their spans, in order.
pub(crate) fn pattern_names(pat: &Pat, out: &mut Vec<(String, Span)>) {
    match pat {
        Pat::Ident(binding) => out.push((binding.id.sym.to_string(), binding.id.span)),
        Pat::Array(array) => array.elems.iter().flatten().for_each(|e| pattern_names(e, out)),
        Pat::Object(object) => {
            for prop in &object.props {
                match prop {
                    ObjectPatProp::KeyValue(kv) => pattern_names(&kv.value, out),
                    ObjectPatProp::Assign(assign) => out.push((assign.key.id.sym.to_string(), assign.key.id.span)),
                    ObjectPatProp::Rest(rest) => pattern_names(&rest.arg, out),
                }
            }
        }
        Pat::Assign(assign) => pattern_names(&assign.left, out),
        Pat::Rest(rest) => pattern_names(&rest.arg, out),
        Pat::Invalid(_) | Pat::Expr(_) => {}
    }
}

/// What a pattern does with its names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Binding {
    /// It declares them in the innermost scope.
    Declared(SymbolKind),
    /// They were hoisted, and are now reached and assigned.
    Hoisted,
    /// They exist, and it assigns to them.
    Assigned,
}

impl Checker {
    /// Gives each name of `pat` the part of `ty` it destructures. With `declare`, the names are declared in the
    /// innermost scope; otherwise they were hoisted and are now reached and assigned.
    pub fn bind_pattern(&mut self, pat: &Pat, ty: TypeId, declare: Option<SymbolKind>) {
        let binding = declare.map_or(Binding::Hoisted, Binding::Declared);
        self.bind_pattern_in(pat, ty, binding, false);
    }

    /// [`Checker::bind_pattern`] for a parameter with neither annotation nor contextual type: each name it binds
    /// without a default implicitly has an `any` type (TS7031).
    pub fn bind_untyped_pattern(&mut self, pat: &Pat) {
        self.bind_pattern_in(pat, well_known::ERROR, Binding::Declared(SymbolKind::Parameter), true);
    }

    pub(crate) fn bind_pattern_in(&mut self, pat: &Pat, ty: TypeId, binding: Binding, implicit: bool) {
        match pat {
            Pat::Ident(name) if binding == Binding::Assigned => self.assign_piece(&Expr::Ident(name.id.clone()), ty),
            Pat::Ident(name) => {
                if implicit && ty == well_known::ERROR {
                    let message = format!("Binding element '{}' implicitly has an 'any' type.", name.id.sym);
                    self.report_numbered(codes::IMPLICIT_ANY, 7031, name.id.span, message);
                }
                let index = match binding {
                    Binding::Declared(kind) => Some(self.declare(&name.id.sym, ty, kind, name.id.span)),
                    _ => self.lookup(&name.id.sym),
                };
                if let Some(index) = index {
                    self.ir.reference(self.file, &name.id, index);
                    let symbol = &mut self.symbols[index];
                    symbol.ty = ty;
                    symbol.reached = true;
                    self.mark_assigned(index);
                }
            }
            Pat::Array(array) => self.bind_array(array, ty, binding, implicit),
            Pat::Object(object) => self.bind_object(object, ty, binding, implicit),
            Pat::Assign(assign) => {
                let piece = self.with_default(ty, &assign.right);
                self.bind_pattern_in(&assign.left, piece, binding, implicit);
            }
            // The rest of an array pattern is a binding element like the others (TS7031 when untyped).
            Pat::Rest(rest) => self.bind_pattern_in(&rest.arg, ty, binding, implicit),
            Pat::Expr(target) => self.assign_piece(target, ty),
            Pat::Invalid(_) => {}
        }
    }

    /// The type of a part of type `ty` that takes `default` when it is `undefined`.
    fn with_default(&mut self, ty: TypeId, default: &Expr) -> TypeId {
        let defined = self.types.without_undefined(ty);
        // A literal that fits the part is one: `[]` for a `number[]` is no `never[]`.
        if matches!(default, Expr::Array(_) | Expr::Object(_)) && defined != well_known::NEVER {
            let reported = self.diagnostics.len();
            self.check_against(default, defined, default.span(), false);
            if self.diagnostics.len() == reported {
                return defined;
            }
            self.diagnostics.truncate(reported);
        }
        let default = self.check_expr(default, Some(defined));
        let default = self.types.widen(default);
        self.types.union(&[defined, default])
    }

    fn bind_array(&mut self, array: &rtc_swc::ast::ArrayPat, ty: TypeId, binding: Binding, implicit: bool) {
        if !self.iterable(ty) {
            let shown = self.types.display(ty);
            let message = format!("Type '{shown}' must have a '[Symbol.iterator]()' method that returns an iterator.");
            self.report_official(2488, array.span, message);
        }
        for (i, element) in array.elems.iter().enumerate() {
            let Some(element) = element else { continue };
            let piece = if let Pat::Rest(_) = element {
                self.rest_of(ty, i)
            } else {
                let position = u32::try_from(i).map_or(f64::INFINITY, f64::from);
                self.check_tuple_index(ty, position, element.span());
                self.element_at(ty, i)
            };
            self.bind_pattern_in(element, piece, binding, implicit);
        }
    }

    fn bind_object(&mut self, object: &rtc_swc::ast::ObjectPat, ty: TypeId, binding: Binding, implicit: bool) {
        let mut taken: Vec<String> = Vec::new();
        for prop in &object.props {
            match prop {
                ObjectPatProp::KeyValue(kv) => {
                    let name = crate::classes::prop_name(&kv.key).unwrap_or_default();
                    let piece = self.destructured(ty, &name, kv.key.span());
                    self.bind_pattern_in(&kv.value, piece, binding, implicit);
                    taken.push(name);
                }
                ObjectPatProp::Assign(assign) => {
                    let piece = self.destructured(ty, &assign.key.id.sym, assign.key.id.span);
                    let piece = assign.value.as_ref().map_or(piece, |default| self.with_default(piece, default));
                    self.bind_pattern_in(&Pat::Ident(assign.key.clone()), piece, binding, implicit);
                    taken.push(assign.key.id.sym.to_string());
                }
                // `unknown` is no object type to copy the rest of (TS2700).
                ObjectPatProp::Rest(rest) if ty == well_known::UNKNOWN => {
                    let message = "Rest types may only be created from object types.".to_owned();
                    self.report_official(2700, rest.arg.span(), message);
                    self.bind_pattern_in(&rest.arg, well_known::ERROR, binding, false);
                }
                ObjectPatProp::Rest(rest) => {
                    let rest_type = self.object_rest(ty, &taken);
                    self.bind_pattern_in(&rest.arg, rest_type, binding, false);
                }
            }
        }
    }

    /// What `...rest` of an object pattern holds: the own public data properties of the value the pattern does not
    /// name; a class's methods and accessors stay on its prototype, and its private and protected members are not
    /// copied.
    fn object_rest(&mut self, ty: TypeId, taken: &[String]) -> TypeId {
        let expanded = self.types.expand(ty);
        // A type parameter is destructured as its constraint.
        if let Type::Param(param) = self.types.get(expanded) {
            return match self.types.constraint(*param) {
                Some(constraint) if constraint != expanded => self.object_rest(constraint, taken),
                _ => well_known::ERROR,
            };
        }
        let properties = match self.types.get(expanded).clone() {
            Type::Object { properties, .. } => properties,
            // A class value copies its statics.
            Type::Class(id) => self.classes[id as usize].statics.clone(),
            _ => return well_known::ERROR,
        };
        let prototype = self.classes.iter().find(|c| c.instance == expanded).map(|c| c.prototype_members.clone());
        let kept: Vec<Property> = properties
            .into_iter()
            .filter(|p| !taken.contains(&p.name))
            .filter(|p| p.access == crate::intern::Access::Public)
            .filter(|p| prototype.as_ref().is_none_or(|names| !names.contains(&p.name)))
            .collect();
        self.types.intern(Type::Object { properties: kept, calls: Vec::new() })
    }

    /// The property `name` of a value of type `ty` an object pattern reads: TS2339 when it has none.
    fn destructured(&mut self, ty: TypeId, name: &str, at: Span) -> TypeId {
        // `unknown` has no properties to destructure.
        if let Some(piece) = self.property(ty, name).filter(|_| ty != well_known::UNKNOWN) {
            return piece;
        }
        self.missing_property(ty, name, at);
        well_known::ERROR
    }

    /// Whether a value of type `ty` can be iterated: an array, a tuple or a string in every member.
    pub fn iterable(&self, ty: TypeId) -> bool {
        self.types.members(ty).iter().all(|m| match self.types.get(*m) {
            Type::Error | Type::Array { .. } | Type::Tuple { .. } | Type::String | Type::StringLiteral(_) => true,
            // A type parameter is iterable when its constraint is.
            Type::Param(param) => self.types.constraint(*param).is_some_and(|c| c != *m && self.iterable(c)),
            _ => self.iterated(*m).is_some(),
        })
    }

    /// The type of element `i` of an array or tuple destructured: a tuple's element, or an array's element that
    /// may be `undefined` (`noUncheckedIndexedAccess`).
    fn element_at(&mut self, ty: TypeId, i: usize) -> TypeId {
        match self.types.get(ty).clone() {
            Type::Tuple { elements, .. } => elements.get(i).copied().unwrap_or(well_known::UNDEFINED),
            Type::Array { element, .. } => self.types.union(&[element, well_known::UNDEFINED]),
            Type::String | Type::StringLiteral(_) => self.types.union(&[well_known::STRING, well_known::UNDEFINED]),
            _ => well_known::ERROR,
        }
    }

    /// The type of a rest element from position `i`: an array of the elements left.
    fn rest_of(&mut self, ty: TypeId, i: usize) -> TypeId {
        match self.types.get(ty).clone() {
            Type::Tuple { elements, .. } => {
                let left = elements.get(i..).map(<[TypeId]>::to_vec).unwrap_or_default();
                self.types.intern(Type::Tuple { elements: left, readonly: false })
            }
            Type::Array { element, .. } => self.types.intern(Type::Array { element, readonly: false }),
            _ => well_known::ERROR,
        }
    }
}
