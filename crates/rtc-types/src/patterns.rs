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

/// What a pattern does with the pieces it takes from a value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PatternUse {
    /// Declares names, each with the type of its piece.
    #[default]
    Declares,
    /// Declares names of the types its annotation says, which each default must fit.
    Annotated,
    /// Assigns names and members that exist.
    Assigns,
}

impl Checker {
    /// Gives each name of `pat` the part of `ty` it destructures. With `declare`, the names are declared in the
    /// innermost scope; otherwise they were hoisted and are now reached and assigned.
    pub fn bind_pattern(&mut self, pat: &Pat, ty: TypeId, declare: Option<SymbolKind>) {
        self.bind_pattern_in(pat, ty, declare, false);
    }

    /// [`Checker::bind_pattern`] for a parameter with neither annotation nor contextual type: each name it binds
    /// without a default implicitly has an `any` type (TS7031).
    pub fn bind_untyped_pattern(&mut self, pat: &Pat) {
        self.bind_pattern_in(pat, well_known::ERROR, Some(SymbolKind::Parameter), true);
    }

    fn bind_pattern_in(&mut self, pat: &Pat, ty: TypeId, declare: Option<SymbolKind>, implicit: bool) {
        match pat {
            Pat::Ident(binding) if self.declared.pattern == PatternUse::Assigns => {
                self.assign_piece_to_name(&binding.id, ty)
            }
            Pat::Ident(binding) => {
                if implicit && ty == well_known::ERROR {
                    let message = format!("Binding element '{}' implicitly has an 'any' type.", binding.id.sym);
                    self.report_numbered(codes::IMPLICIT_ANY, 7031, binding.id.span, message);
                }
                let index = match declare {
                    Some(kind) => Some(self.declare(&binding.id.sym, ty, kind, binding.id.span)),
                    None => self.lookup(&binding.id.sym),
                };
                // An assignment through a pattern to a name that does not exist is an unknown name (TS2304).
                if index.is_none() {
                    self.read_name(&binding.id);
                }
                if let Some(index) = index {
                    let symbol = &mut self.symbols[index];
                    symbol.ty = ty;
                    symbol.reached = true;
                    self.mark_assigned(index);
                }
            }
            Pat::Array(array) => self.bind_array(array, ty, declare, implicit),
            Pat::Object(object) => self.bind_object(object, ty, declare, implicit),
            Pat::Assign(assign) => {
                let piece = self.with_default(ty, &assign.right, pattern_start(&assign.left));
                self.bind_pattern_in(&assign.left, piece, declare, implicit);
            }
            // The rest of an array pattern is a binding element like the others (TS7031 when untyped).
            Pat::Rest(rest) => self.bind_pattern_in(&rest.arg, ty, declare, implicit),
            Pat::Expr(expr) => {
                let outer = std::mem::take(&mut self.declared.pattern);
                self.assign_piece(expr, ty);
                self.declared.pattern = outer;
            }
            Pat::Invalid(_) => {}
        }
    }

    /// What a piece of type `ty` with a default holds: the default where the piece is `undefined`.
    /// Where the pattern has an annotation the default must fit it (TS2322 at the piece, which starts at `at`).
    fn with_default(&mut self, ty: TypeId, default: &Expr, at: Span) -> TypeId {
        let outer = std::mem::take(&mut self.declared.pattern);
        let defined = self.types.without_undefined(ty);
        let annotated = outer == PatternUse::Annotated && defined != well_known::ERROR;
        let default = if annotated {
            self.check_against(default, defined, at, false)
        } else {
            self.check_expr(default, Some(defined).filter(|ty| *ty != well_known::NEVER))
        };
        self.declared.pattern = outer;
        if annotated {
            return defined;
        }
        let default = self.types.widen(default);
        self.types.union(&[defined, default])
    }

    fn bind_array(&mut self, array: &rtc_swc::ast::ArrayPat, ty: TypeId, declare: Option<SymbolKind>, implicit: bool) {
        if !self.iterable(ty) {
            self.report_not_iterable(ty, array.span);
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
            self.bind_pattern_in(element, piece, declare, implicit);
        }
    }

    fn bind_object(
        &mut self,
        object: &rtc_swc::ast::ObjectPat,
        ty: TypeId,
        declare: Option<SymbolKind>,
        implicit: bool,
    ) {
        let mut taken: Vec<String> = Vec::new();
        for prop in &object.props {
            match prop {
                ObjectPatProp::KeyValue(kv) => {
                    let name = crate::classes::prop_name(&kv.key).unwrap_or_default();
                    let piece = self.destructured(ty, &name, kv.key.span());
                    self.bind_pattern_in(&kv.value, piece, declare, implicit);
                    taken.push(name);
                }
                ObjectPatProp::Assign(assign) => {
                    let piece = self.destructured(ty, &assign.key.id.sym, assign.key.id.span);
                    let piece = match &assign.value {
                        Some(default) => self.with_default(piece, default, assign.key.id.span),
                        None => piece,
                    };
                    self.bind_pattern_in(&Pat::Ident(assign.key.clone()), piece, declare, implicit);
                    taken.push(assign.key.id.sym.to_string());
                }
                // `unknown` is no object type to copy the rest of (TS2700).
                ObjectPatProp::Rest(rest) if ty == well_known::UNKNOWN => {
                    let message = "Rest types may only be created from object types.".to_owned();
                    self.report_official(2700, rest.arg.span(), message);
                    self.bind_pattern(&rest.arg, well_known::ERROR, declare);
                }
                ObjectPatProp::Rest(rest) => {
                    let rest_type = self.object_rest(ty, &taken);
                    self.bind_pattern(&rest.arg, rest_type, declare);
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
            .filter(|p| p.name != crate::library::CLASS && !taken.contains(&p.name))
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

    /// TS2488 for a value of type `ty` iterated at `at`.
    pub(crate) fn report_not_iterable(&mut self, ty: TypeId, at: Span) {
        let shown = self.types.display(ty);
        let message = format!("Type '{shown}' must have a '[Symbol.iterator]()' method that returns an iterator.");
        self.report_official(2488, at, message);
    }

    /// Reports a value of type `ty` that nothing iterates: TS2488, or TS2504 where an asynchronous iterator would do.
    pub(crate) fn check_iterated(&mut self, ty: TypeId, at: Span, is_async: bool) {
        if is_async && !self.iterable_async(ty) {
            let shown = self.types.display(ty);
            let message =
                format!("Type '{shown}' must have a '[Symbol.asyncIterator]()' method that returns an async iterator.");
            self.report_official(2504, at, message);
        } else if !is_async && !self.iterable(ty) {
            self.report_not_iterable(ty, at);
        }
    }

    /// Whether a value of type `ty` can be iterated: an array, a tuple, a string or a value with a
    /// `[Symbol.iterator]()` in every member.
    pub fn iterable(&mut self, ty: TypeId) -> bool {
        self.types.members(ty).iter().all(|m| match self.types.get(*m) {
            Type::Error | Type::Array { .. } | Type::Tuple { .. } | Type::String | Type::StringLiteral(_) => true,
            // A type parameter is iterable when its constraint is.
            Type::Param(param) => match self.types.constraint(*param) {
                Some(constraint) => constraint != *m && self.iterable(constraint),
                None => false,
            },
            _ => !self.iterates_async_alone(*m) && (self.iterated(*m).is_some() || self.iterator_element(*m).is_some()),
        })
    }

    /// Whether `for await…of` and the `yield*` of an asynchronous generator iterate a value of type `ty`.
    pub(crate) fn iterable_async(&mut self, ty: TypeId) -> bool {
        self.types.members(ty).iter().all(|m| self.iterates_async_alone(*m) || self.iterable(*m))
    }

    /// The type of element `i` of an array or tuple destructured: a tuple's element, or an array's element that
    /// may be `undefined` (`noUncheckedIndexedAccess`).
    fn element_at(&mut self, ty: TypeId, i: usize) -> TypeId {
        match self.types.get(ty).clone() {
            Type::Tuple { elements, .. } => elements.get(i).copied().unwrap_or(well_known::UNDEFINED),
            Type::Array { element, .. } => self.types.union(&[element, well_known::UNDEFINED]),
            Type::String | Type::StringLiteral(_) => self.types.union(&[well_known::STRING, well_known::UNDEFINED]),
            Type::Object { .. } | Type::Instance { .. } => match self.iterator_element(ty) {
                Some(element) => self.types.union(&[element, well_known::UNDEFINED]),
                None => well_known::ERROR,
            },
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

/// Where a piece of a pattern starts being written: a name, without its annotation.
fn pattern_start(pattern: &Pat) -> Span {
    match pattern {
        Pat::Ident(binding) => binding.id.span,
        other => other.span(),
    }
}
