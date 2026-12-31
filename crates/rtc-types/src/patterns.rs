//! Destructuring: the names a pattern binds and the type each takes from the value destructured.

use rtc_swc::ast::{ArrayLit, ArrayPat, Expr, ObjectLit, ObjectPat, ObjectPatProp, Pat, PropName};
use rtc_swc::common::Span;

use rtc_swc::common::Spanned;

use crate::binder::{Checker, SymbolKind};
use crate::codes;
use crate::delegation::Stepper;
use crate::flow::Place;
use crate::intern::{Interner, Parameter, Property, Type, TypeId, well_known};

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

/// The value an object literal gives property `name`.
fn literal_value<'a>(object: &'a ObjectLit, name: &str) -> Option<&'a Expr> {
    object.props.iter().find_map(|prop| match prop {
        rtc_swc::ast::PropOrSpread::Prop(prop) => match prop.as_ref() {
            rtc_swc::ast::Prop::KeyValue(kv) if crate::classes::prop_name(&kv.key).as_deref() == Some(name) => {
                Some(kv.value.as_ref())
            }
            _ => None,
        },
        rtc_swc::ast::PropOrSpread::Spread(_) => None,
    })
}

/// What a pattern does with its names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    /// It declares them in the innermost scope.
    New(SymbolKind),
    /// They were hoisted with its declaration, and are now reached and assigned.
    Hoisted,
    /// It assigns names and members declared elsewhere.
    Assigned,
}

/// Where the type a pattern destructures comes from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// Nothing gives it one: each name without a default is implicitly `any`.
    Untyped,
    /// The value destructured, or a context.
    Inferred,
    /// An annotation, which the defaults inside the pattern must fit.
    Annotated,
}

impl Origin {
    /// The origin of what is under a default: the default types what nothing else does.
    fn with_default(self) -> Self {
        if self == Origin::Untyped { Origin::Inferred } else { self }
    }
}

impl Checker {
    /// Gives each name of `pat` the part of `ty` it destructures, declaring or assigning it as `binding` says.
    pub fn bind_pattern(&mut self, pat: &Pat, ty: TypeId, binding: Binding) {
        self.bind_pattern_in(pat, ty, binding, Origin::Inferred);
    }

    /// [`Checker::bind_pattern`] for a pattern with a type annotation, which its defaults must fit (TS2322).
    pub fn bind_annotated_pattern(&mut self, pat: &Pat, ty: TypeId, binding: Binding) {
        self.bind_pattern_in(pat, ty, binding, Origin::Annotated);
    }

    /// [`Checker::bind_pattern`] for a parameter with neither annotation nor contextual type: each name it binds
    /// without a default implicitly has an `any` type (TS7031).
    pub fn bind_untyped_pattern(&mut self, pat: &Pat) {
        self.bind_pattern_in(pat, well_known::ERROR, Binding::New(SymbolKind::Parameter), Origin::Untyped);
    }

    /// TS7031 at `at`, where a pattern binds `name`.
    pub(crate) fn report_untyped_element(&mut self, name: &str, at: Span) {
        let message = format!("Binding element '{name}' implicitly has an 'any' type.");
        self.report_numbered(codes::IMPLICIT_ANY, 7031, at, message);
    }

    fn bind_pattern_in(&mut self, pat: &Pat, ty: TypeId, binding: Binding, origin: Origin) {
        match pat {
            Pat::Ident(name) if binding == Binding::Assigned => self.assign_piece(&Expr::Ident(name.id.clone()), ty),
            Pat::Ident(name) => {
                if origin == Origin::Untyped && ty == well_known::ERROR {
                    self.report_untyped_element(&name.id.sym, name.id.span);
                }
                let index = match binding {
                    Binding::New(kind) => Some(self.declare(&name.id.sym, ty, kind, name.id.span)),
                    Binding::Hoisted | Binding::Assigned => self.lookup(&name.id.sym),
                };
                if let Some(index) = index {
                    self.ir.reference(self.file, &name.id, index);
                    let symbol = &mut self.symbols[index];
                    symbol.ty = ty;
                    symbol.reached = true;
                    self.mark_assigned(index);
                }
            }
            Pat::Array(array) => self.bind_array(array, ty, binding, origin),
            Pat::Object(object) => {
                if object.props.is_empty() {
                    self.check_empty_pattern(ty, object.span);
                }
                self.bind_object(object, ty, binding, origin);
            }
            Pat::Assign(assign) => {
                let piece = self.with_default(ty, &assign.left, &assign.right, origin);
                self.bind_pattern_in(&assign.left, piece, binding, origin.with_default());
            }
            // The rest of an array pattern is a binding element like the others (TS7031 when untyped).
            Pat::Rest(rest) => {
                self.bind_pattern_in(&rest.arg, ty, binding, origin);
                self.record_rest(rest.arg.span());
            }
            Pat::Expr(expr) => self.assign_piece(expr, ty),
            Pat::Invalid(_) => {}
        }
    }

    /// `{}` reads no property, but its value may be neither `null` nor `undefined` (TS2531, TS2532, TS2533).
    fn check_empty_pattern(&mut self, ty: TypeId, at: Span) {
        let members = self.types.members(ty);
        let (null, undefined) = (members.contains(&well_known::NULL), members.contains(&well_known::UNDEFINED));
        let (code, number, what) = match (null, undefined) {
            (true, false) => (codes::POSSIBLY_NULL, 2531, "'null'"),
            (false, true) => (codes::POSSIBLY_UNDEFINED, 2532, "'undefined'"),
            (true, true) => (codes::POSSIBLY_UNDEFINED, 2533, "'null' or 'undefined'"),
            (false, false) => return,
        };
        self.report_numbered(code, number, at, format!("Object is possibly {what}."));
    }

    /// TS7022 for `{ a = 0, b = a } = {}`: the pattern gives its default `{}` a type, which needs the type of `b`'s
    /// default, `a`, a name of the pattern itself.
    pub(crate) fn check_pattern_cycle(&mut self, pat: &Pat) {
        let Pat::Assign(assign) = pat else { return };
        let (Pat::Object(pattern), Expr::Object(_)) = (assign.left.as_ref(), assign.right.as_ref()) else { return };
        if pattern.type_ann.is_some() {
            return;
        }
        for (at, prop) in pattern.props.iter().enumerate() {
            match prop {
                ObjectPatProp::KeyValue(kv) => self.check_pattern_cycle(&kv.value),
                ObjectPatProp::Assign(own) => {
                    let Some(Expr::Ident(read)) = own.value.as_deref() else { continue };
                    let earlier = pattern.props[..at].iter().find_map(|p| match p {
                        ObjectPatProp::Assign(other) if other.key.id.sym == read.sym => Some(other.key.id.span),
                        _ => None,
                    });
                    if let Some(span) = earlier {
                        let message = format!(
                            "'{}' implicitly has type 'any' because it does not have a type annotation and is referenced directly or indirectly in its own initializer.",
                            read.sym
                        );
                        self.report_numbered(codes::IMPLICIT_ANY, 7022, span, message);
                    }
                }
                ObjectPatProp::Rest(_) => {}
            }
        }
    }

    /// The type a binding with a default holds: what it destructures when that is not `undefined`, or the default,
    /// which the destructured type gives its context. One that destructures nothing typed holds its default's type.
    fn with_default(&mut self, ty: TypeId, pat: &Pat, value: &Expr, origin: Origin) -> TypeId {
        self.on_default(value, |c| c.type_with_default(ty, pat, value, origin))
    }

    /// Runs `check` over the default `value`, which may not run: what it assigns is not certain after it.
    pub(crate) fn on_default(&mut self, value: &Expr, check: impl FnOnce(&mut Self) -> TypeId) -> TypeId {
        self.checked_on_path(value, (Vec::new(), Vec::new()), |c| c.on_operand(value, &[], check))
    }

    fn type_with_default(&mut self, ty: TypeId, pat: &Pat, value: &Expr, origin: Origin) -> TypeId {
        if ty == well_known::ERROR {
            return self.default_value(pat, value);
        }
        let known = self.read_as(ty);
        let may_lack = self.types.members(known).contains(&well_known::UNDEFINED);
        let defined = self.types.without_undefined(if may_lack { known } else { ty });
        if origin == Origin::Annotated {
            // The annotation around the pattern types the name: its default must fit. One that may be `undefined` leaves
            // that in the type.
            let is_literal = matches!(value, Expr::Lit(_) | Expr::Tpl(_) | Expr::Array(_) | Expr::Object(_));
            let default = self.check_against(value, if is_literal { defined } else { ty }, pat.span(), false);
            return if self.types.without_undefined(default) == default { defined } else { ty };
        }
        let default = self.check_expr(value, Some(defined));
        let default = self.opened_by_pattern(pat, value, default);
        let default = if self.assignable(default, defined) { defined } else { self.types.widen(default) };
        self.types.union(&[defined, default])
    }

    /// The widened type of a default of `pat`: a tuple for an array literal an array pattern destructures.
    pub(crate) fn default_value(&mut self, pat: &Pat, value: &Expr) -> TypeId {
        let ty = self.destructured_init(pat, value);
        self.types.widen(ty)
    }

    /// The type of literal `init`, of type `ty`, as `pattern` destructures it: what the pattern gives a default and the
    /// literal leaves out is there, typed by its default.
    pub(crate) fn opened_by_pattern(&mut self, pattern: &Pat, init: &Expr, ty: TypeId) -> TypeId {
        match (pattern, crate::pattern_literals::written(init), self.types.get(ty).clone()) {
            (Pat::Object(pattern), Expr::Object(object), Type::Object { mut properties, calls }) => {
                self.open_properties(pattern, object, &mut properties);
                properties.sort_by(|a, b| a.name.cmp(&b.name));
                self.types.intern(Type::Object { properties, calls })
            }
            (Pat::Array(pattern), Expr::Array(array), Type::Tuple { mut elements, readonly, mut shape }) => {
                shape.optional += self.open_elements(pattern, array, &mut elements);
                self.types.intern(Type::Tuple { elements, readonly, shape })
            }
            // An array literal inside the literal is a tuple under an array pattern too.
            (Pat::Array(_), Expr::Array(array), Type::Array { .. })
                if array.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none())) =>
            {
                let tuple = self.written_tuple(array);
                self.opened_by_pattern(pattern, init, tuple)
            }
            (Pat::Assign(assign), ..) => self.opened_by_pattern(&assign.left, init, ty),
            _ => ty,
        }
    }

    /// [`Checker::opened_by_pattern`] for the `properties` of an object literal.
    fn open_properties(&mut self, pattern: &ObjectPat, object: &ObjectLit, properties: &mut Vec<Property>) {
        for prop in &pattern.props {
            let (name, value, default) = match prop {
                ObjectPatProp::KeyValue(pair) => {
                    let Some(name) = self.pattern_key(&pair.key) else { continue };
                    (name, Some(pair.value.as_ref()), default_of(&pair.value))
                }
                ObjectPatProp::Assign(assign) => (assign.key.id.sym.to_string(), None, assign.value.as_deref()),
                ObjectPatProp::Rest(_) => continue,
            };
            if let Some(at) = properties.iter().position(|p| p.name == name) {
                if let (Some(value), Some(given)) = (value, literal_value(object, &name)) {
                    properties[at].ty = self.opened_by_pattern(value, given, properties[at].ty);
                }
            } else if let Some(default) = default {
                let ty = self.written_type_of(default);
                properties.push(Property { optional: true, ..Property::new(name, ty) });
            }
        }
    }

    /// [`Checker::opened_by_pattern`] for the `elements` of an array literal; how many the pattern adds.
    fn open_elements(&mut self, pattern: &ArrayPat, array: &ArrayLit, elements: &mut Vec<TypeId>) -> usize {
        let mut added = 0;
        for (at, wanted) in pattern.elems.iter().enumerate() {
            match (wanted, elements.get(at).copied()) {
                (Some(wanted), Some(element)) => {
                    if let Some(Some(given)) = array.elems.get(at) {
                        elements[at] = self.opened_by_pattern(wanted, &given.expr, element);
                    }
                }
                (Some(Pat::Assign(_)) | None, None) => {
                    let default = wanted.as_ref().and_then(default_of);
                    elements.push(default.map_or(well_known::ERROR, |default| self.written_type_of(default)));
                    added += 1;
                }
                // A hole of the pattern over an element that the literal has.
                (None, Some(_)) => {}
                _ => break,
            }
        }
        added
    }

    /// The type a default gives without checking it: that of a literal.
    fn written_type_of(&mut self, default: &Expr) -> TypeId {
        match default {
            Expr::Lit(lit) => {
                let ty = self.literal_type(lit);
                self.types.widen(ty)
            }
            _ => well_known::ERROR,
        }
    }

    /// The tuple of the widened types of the elements an array literal writes, already checked.
    fn written_tuple(&mut self, array: &ArrayLit) -> TypeId {
        let mut elements = Vec::new();
        for element in array.elems.iter().flatten() {
            let ty = self.ir.type_of(self.file, &element.expr).unwrap_or(well_known::ERROR);
            elements.push(self.types.widen(ty));
        }
        self.types.tuple(elements, false, crate::tuples::TupleShape::default())
    }

    fn bind_array(&mut self, array: &ArrayPat, ty: TypeId, binding: Binding, origin: Origin) {
        self.ir.array_pattern(self.file, array.span, ty);
        if !self.iterable(ty) {
            self.report_not_iterable(ty, array.span);
        }
        self.check_sends_nothing(ty, array.span, Stepper::Destructuring, false);
        let known = std::mem::take(&mut self.declared.narrowed_parts);
        for (i, element) in array.elems.iter().enumerate() {
            let Some(element) = element else { continue };
            let narrowed = known.get(&format!("[{i}]")).copied().filter(|_| !matches!(element, Pat::Rest(_)));
            let piece = if let Some(narrowed) = narrowed {
                narrowed
            } else if let Pat::Rest(_) = element {
                self.rest_of(ty, i)
            } else {
                let position = u32::try_from(i).map_or(f64::INFINITY, f64::from);
                let list = if self.types.waits(ty) { self.constraint_of(ty) } else { ty };
                self.check_tuple_index(list, position, element.span());
                self.element_at(ty, i)
            };
            self.check_part_default(element, binding == Binding::Assigned);
            self.bind_pattern_in(element, piece, binding, origin);
            let declared = if narrowed.is_some() { self.element_at(ty, i) } else { piece };
            self.read_as_narrowed(element.span(), declared, narrowed);
        }
    }

    fn bind_object(&mut self, object: &ObjectPat, ty: TypeId, binding: Binding, origin: Origin) {
        self.ir.context(self.file, object.span, ty);
        let place = self.declared.pattern_place.take();
        let mut taken: Vec<String> = Vec::new();
        for prop in &object.props {
            match prop {
                ObjectPatProp::KeyValue(kv) => {
                    let (piece, name) = self.destructured_key(ty, &kv.key);
                    let has_default = matches!(kv.value.as_ref(), Pat::Assign(_));
                    let known = place.as_ref().filter(|_| !has_default);
                    let declared = piece;
                    let (inner, piece) = self.piece_at(known, name.as_deref(), piece);
                    self.declared.pattern_place = inner.filter(|_| matches!(kv.value.as_ref(), Pat::Object(_)));
                    self.check_part_default(&kv.value, binding == Binding::Assigned);
                    self.bind_pattern_in(&kv.value, piece, binding, origin);
                    // Binding it may have noted what the place that it assigns to had.
                    self.read_as_narrowed(kv.value.span(), declared, Some(piece));
                    taken.extend(name);
                }
                ObjectPatProp::Assign(assign) => {
                    let piece = self.destructured(ty, &assign.key.id.sym, assign.key.id.span);
                    let known = place.as_ref().filter(|_| assign.value.is_none());
                    let declared = piece;
                    let (_, piece) = self.piece_at(known, Some(&assign.key.id.sym), piece);
                    let name = Pat::Ident(assign.key.clone());
                    match &assign.value {
                        Some(value) => {
                            let piece = self.with_default(piece, &name, value, origin);
                            self.bind_pattern_in(&name, piece, binding, origin.with_default());
                        }
                        None => self.bind_pattern_in(&name, piece, binding, origin),
                    }
                    self.read_as_narrowed(assign.key.id.span, declared, Some(piece));
                    taken.push(assign.key.id.sym.to_string());
                }
                // `unknown` is no object type to copy the rest of (TS2700).
                ObjectPatProp::Rest(rest) if ty == well_known::UNKNOWN => {
                    let message = "Rest types may only be created from object types.".to_owned();
                    self.report_official(2700, rest.arg.span(), message);
                    self.bind_pattern(&rest.arg, well_known::ERROR, binding);
                }
                ObjectPatProp::Rest(rest) => {
                    let rest_type = self.object_rest(ty, &taken);
                    self.bind_pattern(&rest.arg, rest_type, binding);
                }
            }
        }
    }

    /// The place of the property `name` of what is at `place`, and its type there: `piece` unless something narrowed it.
    /// A name with a default takes the declared type, so it gives no place.
    fn piece_at(&self, place: Option<&Place>, name: Option<&str>, piece: TypeId) -> (Option<Place>, TypeId) {
        let (Some(place), Some(name)) = (place, name) else { return (None, piece) };
        let (inner, narrowed) = self.property_at(place, name);
        (Some(inner), narrowed.unwrap_or(piece))
    }

    /// What `...rest` of an object pattern holds: the own public data properties of the value the pattern does not
    /// name; a class's methods and accessors stay on its prototype, and its private and protected members are not
    /// copied.
    fn object_rest(&mut self, ty: TypeId, taken: &[String]) -> TypeId {
        let expanded = self.types.expand(ty);
        // What is left of a value of a type parameter may have more than its constraint.
        if matches!(self.types.get(expanded), Type::Param(_) | Type::Utility { .. }) {
            let known = self.constraint_of(expanded);
            let declared = self.types.declared_properties(known);
            let left = declared.iter().filter(|property| !is_copied(property)).map(|property| &property.name);
            let left = left.filter(|name| *name != crate::inferred_members::CLASS);
            let names: Vec<TypeId> =
                taken.iter().chain(left).map(|name| self.types.intern(Type::StringLiteral(name.clone()))).collect();
            if names.is_empty() {
                return expanded;
            }
            let names = self.types.union(&names);
            return self.utility("Omit", &[expanded, names]);
        }
        let properties = match self.types.get(expanded).clone() {
            Type::Object { properties, .. } => properties,
            // What is left of each member.
            Type::Union(members) => {
                let left: Vec<TypeId> = members.iter().map(|member| self.object_rest(*member, taken)).collect();
                return self.types.union(&left);
            }
            // A class value copies its statics.
            Type::Class(id) => self.classes[id as usize].statics.clone(),
            _ => return well_known::ERROR,
        };
        let kept: Vec<Property> = properties
            .into_iter()
            .filter(|p| p.name != crate::inferred_members::CLASS && !taken.contains(&p.name))
            .filter(is_copied)
            .map(Property::copied)
            .collect();
        self.types.object_like(expanded, Type::Object { properties: kept, calls: Vec::new() })
    }

    /// What the key of an object pattern reads from a value of type `ty`, with the key's name when it is known. A
    /// computed key is an index: a literal names a property (TS2339 when there is none), any other string or number
    /// needs an index signature (TS2537), and a value of another type is no index (TS2538).
    fn destructured_key(&mut self, ty: TypeId, key: &PropName) -> (TypeId, Option<String>) {
        if let PropName::BigInt(name) = key {
            self.report_no_index("bigint", name.span);
            return (well_known::ERROR, None);
        }
        let PropName::Computed(computed) = key else {
            let name = crate::classes::prop_name(key).unwrap_or_default();
            return (self.destructured(ty, &name, key.span()), Some(name));
        };
        let before = self.diagnostics.len();
        let index = self.check_expr(&computed.expr, None);
        let failed = index == well_known::ERROR && self.diagnostics.len() > before;
        if let Some(name) = crate::classes::prop_name(key) {
            return (self.destructured_at(ty, &name, computed.expr.span(), computed.span), Some(name));
        }
        let at = computed.expr.span();
        self.check_index_name(index, computed.span);
        if let Some(name) = self.literal_name(index).or_else(|| self.symbol_key_name(&computed.expr)) {
            let piece = if ty == well_known::ERROR { ty } else { self.destructured_at(ty, &name, at, computed.span) };
            return (piece, Some(name));
        }
        // A key of a union of literals reads any of their properties.
        let members = self.types.members(index);
        let names: Vec<String> = members.iter().filter_map(|member| self.literal_name(*member)).collect();
        if !names.is_empty() && names.len() == members.len() && ty != well_known::ERROR {
            let pieces: Vec<TypeId> = names.iter().map(|name| self.destructured(ty, name, at)).collect();
            return (self.types.union(&pieces), None);
        }
        (self.destructured_index(ty, index, failed, at), None)
    }

    /// The type of `object[index]` for an index that is no single literal, as an object pattern reads it.
    fn destructured_index(&mut self, object: TypeId, index: TypeId, failed: bool, at: Span) -> TypeId {
        if object == well_known::ERROR {
            return object;
        }
        if self.types.waits(object) || self.types.waits(index) {
            self.check_index_type(object, index, at);
            return self.known_indexed(object, index);
        }
        let members = self.types.members(index);
        let usable = |m: &TypeId| {
            matches!(self.types.get(*m), Type::String | Type::Number | Type::Symbol | Type::Error)
                || self.literal_name(*m).is_some()
        };
        if failed || !members.iter().all(usable) {
            let shown = self.types.display(index);
            self.report_no_index(&shown, at);
            return well_known::ERROR;
        }
        let expanded = self.types.expand(object);
        let elements = matches!(self.types.get(expanded), Type::Array { .. } | Type::Tuple { .. } | Type::String);
        if index == well_known::ERROR || (elements && index == well_known::NUMBER) {
            return self.element_of(expanded);
        }
        let given: Option<Vec<TypeId>> =
            members.iter().map(|member| self.indexed_by_signature(expanded, *member)).collect();
        if let Some(mut given) = given {
            // Nothing says that the key is there.
            given.push(well_known::UNDEFINED);
            return self.types.union(&given);
        }
        let shown = (self.types.display(object), self.types.display(index));
        let message = format!("Type '{}' has no matching index signature for type '{}'.", shown.0, shown.1);
        self.report_official(2537, at, message);
        well_known::ERROR
    }

    /// `{}`, the object type without members.
    pub(crate) fn empty_object(&mut self) -> TypeId {
        self.types.intern(Type::Object { properties: Vec::new(), calls: Vec::new() })
    }

    /// The property `name` of a value of type `ty` an object pattern reads: TS2339 when it has none.
    fn destructured(&mut self, ty: TypeId, name: &str, at: Span) -> TypeId {
        self.destructured_at(ty, name, at, at)
    }

    /// Whether `ty` is an array or a tuple.
    fn is_list(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), Type::Array { .. } | Type::Tuple { .. })
    }

    /// [`Self::destructured`] for a key at `key`, brackets included, where a member that is not accessible is reported.
    fn destructured_at(&mut self, ty: TypeId, name: &str, at: Span, key: Span) -> TypeId {
        // `unknown` has no properties to destructure.
        if let Some(piece) = self.property(ty, name).filter(|_| ty != well_known::UNKNOWN) {
            self.check_access(ty, &rtc_swc::ast::IdentName { span: key, sym: name.into() });
            return piece;
        }
        // An array or a tuple is read by position too: `{ 0: first } = list`.
        if let Ok(position) = name.parse::<usize>()
            && self.types.members(ty).iter().all(|list| self.is_list(*list))
        {
            return self.element_at(ty, position);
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
            Type::Error
            | Type::Array { .. }
            | Type::Tuple { .. }
            | Type::String
            | Type::Template { .. }
            | Type::StringLiteral(_) => true,
            // A type parameter is iterable when its constraint is.
            Type::Param(param) => match self.types.constraint(*param) {
                Some(constraint) => constraint != *m && self.iterable(constraint),
                None => false,
            },
            Type::Utility { .. } => {
                let known = self.read_as(*m);
                known == *m || self.iterable(known)
            }
            Type::Intersection(members) => {
                let members = members.clone();
                members.into_iter().any(|member| self.iterable(member))
            }
            _ => !self.iterates_async_alone(*m) && self.iterated(*m).is_some(),
        })
    }

    /// Whether `for await…of` and the `yield*` of an asynchronous generator iterate a value of type `ty`.
    pub(crate) fn iterable_async(&mut self, ty: TypeId) -> bool {
        self.types.members(ty).iter().all(|m| self.iterates_async_alone(*m) || self.iterable(*m))
    }

    /// The type of element `i` of an array or tuple destructured: a tuple's element, or an array's element that
    /// may be `undefined` (`noUncheckedIndexedAccess`).
    pub(crate) fn element_at(&mut self, ty: TypeId, i: usize) -> TypeId {
        match self.types.get(ty).clone() {
            Type::Tuple { elements, shape, .. } => {
                self.tuple_element(&elements, shape, i).unwrap_or(well_known::UNDEFINED)
            }
            Type::Array { element, .. } => self.types.union(&[element, well_known::UNDEFINED]),
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => {
                self.types.union(&[well_known::STRING, well_known::UNDEFINED])
            }
            Type::Union(members) => {
                let pieces: Vec<TypeId> = members.iter().map(|member| self.element_at(*member, i)).collect();
                self.types.union(&pieces)
            }
            Type::Param(_) | Type::Utility { .. } => match self.constraint_of(ty) {
                known if self.is_bare(known) => well_known::ERROR,
                known => self.element_at(known, i),
            },
            _ => match self.element_of(ty) {
                well_known::ERROR => well_known::ERROR,
                element => self.types.union(&[element, well_known::UNDEFINED]),
            },
        }
    }

    /// The type of a rest element from position `i`: an array of the elements left.
    fn rest_of(&mut self, ty: TypeId, i: usize) -> TypeId {
        match self.types.get(ty).clone() {
            Type::Tuple { elements, shape, .. } => self.types.tuple_from(&elements, shape, i),
            Type::Union(members) if members.iter().any(|m| matches!(self.types.get(*m), Type::Tuple { .. })) => {
                let pieces: Vec<TypeId> = members.iter().map(|member| self.rest_of(*member, i)).collect();
                self.types.union(&pieces)
            }
            Type::Param(_) | Type::Utility { .. } => match self.constraint_of(ty) {
                known if self.is_bare(known) => well_known::ERROR,
                known => self.rest_of(known, i),
            },
            _ => match self.element_of(ty) {
                well_known::ERROR => well_known::ERROR,
                element => self.types.intern(Type::Array { element, readonly: false }),
            },
        }
    }
}

/// The name a parameter has in a message: its own, or the pattern without its defaults.
pub(crate) fn written_name(pat: &Pat) -> String {
    match pat {
        Pat::Ident(binding) => binding.id.sym.to_string(),
        Pat::Assign(assign) => written_name(&assign.left),
        Pat::Rest(rest) => format!("...{}", written_name(&rest.arg)),
        Pat::Array(array) => {
            let elements: Vec<String> =
                array.elems.iter().map(|e| e.as_ref().map(written_name).unwrap_or_default()).collect();
            format!("[{}]", elements.join(", "))
        }
        Pat::Object(object) if object.props.is_empty() => "{}".to_owned(),
        Pat::Object(object) => {
            let properties: Vec<String> = object.props.iter().map(written_property).collect();
            format!("{{ {} }}", properties.join(", "))
        }
        Pat::Expr(_) | Pat::Invalid(_) => String::new(),
    }
}

fn written_property(property: &ObjectPatProp) -> String {
    match property {
        ObjectPatProp::Assign(assign) => assign.key.id.sym.to_string(),
        ObjectPatProp::KeyValue(pair) => {
            let key = crate::classes::prop_name(&pair.key).unwrap_or_default();
            format!("{key}: {}", written_name(&pair.value))
        }
        ObjectPatProp::Rest(rest) => format!("...{}", written_name(&rest.arg)),
    }
}

/// The parameters of a function as its callers see them: one that may be left out, before another that must be given,
/// must be given too, `undefined` for its default.
pub(crate) fn settle_defaults(types: &mut Interner, mut params: Vec<Parameter>) -> Vec<Parameter> {
    let last = params.iter().rposition(|param| !param.optional && !param.rest).unwrap_or(0);
    for param in params.iter_mut().take(last).filter(|param| param.optional) {
        param.optional = false;
        param.ty = types.union(&[param.ty, well_known::UNDEFINED]);
    }
    params
}

/// The default a pattern gives what it takes.
fn default_of(pat: &Pat) -> Option<&Expr> {
    match pat {
        Pat::Assign(assign) => Some(&assign.right),
        _ => None,
    }
}

/// Whether the rest of an object pattern copies `property`: it is public and the value's own.
fn is_copied(property: &Property) -> bool {
    property.access == crate::intern::Access::Public && property.place != crate::intern::Place::Prototype
}
