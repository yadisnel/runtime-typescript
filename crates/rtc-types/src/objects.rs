//! Object and array literals: their types with the context's help, spreads, methods and getters
//! whose `this` is the literal, and calls that spread an array into a rest parameter.

use rtc_swc::ast::{ArrayLit, Expr, ObjectLit, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::check_decl::Body;
use crate::classes::prop_name;
use crate::codes;
use crate::delegation::Stepper;
use crate::intern::{Parameter, Property, Signature, Type, TypeId, is_index_key, well_known};
use crate::literal_accessors::{getter_annotation, is_getter_of, written_parameter};
use crate::literal_keys::WrittenKeys;
use crate::tuples::TupleShape;

/// A method or a getter of an object literal without a return type, with what its body gives it.
pub(crate) struct FoundMember {
    name: String,
    key: Span,
    pub ty: TypeId,
    /// Whether it is a getter whose literals no annotation says.
    is_fresh: bool,
}

impl Checker {
    /// `ty`, the type of an element of a literal, as the `object` that `asked` has: a list of `{}`, which may hold
    /// primitives, is no list of objects.
    pub(crate) fn empty_as_object(&mut self, ty: TypeId, asked: Option<TypeId>) -> TypeId {
        let asks_object = asked.is_some_and(|asked| self.types.members(asked).contains(&well_known::NON_PRIMITIVE));
        if asks_object && ty == self.empty_object() { well_known::NON_PRIMITIVE } else { ty }
    }

    /// Adds to `elements` those of the literal's `...spread`, and says whether how many they are is known.
    fn add_spread(&mut self, spread: &Expr, elements: &mut Vec<TypeId>) -> bool {
        let iterated = self.check_expr(spread, None);
        if iterated != well_known::NEVER {
            self.check_iterated(iterated, spread.span(), false);
            self.check_sends_nothing(iterated, spread.span(), Stepper::Spread, false);
        }
        let own = self.tuple_elements(iterated);
        let is_counted = own.is_some();
        elements.extend(own.unwrap_or_else(|| vec![self.element_of(iterated)]));
        is_counted
    }

    /// An array literal: a tuple where the context expects one, otherwise an array of the widened element types;
    /// a spread adds the elements of what it spreads.
    pub fn array_literal(&mut self, array: &ArrayLit, expected: Option<TypeId>) -> TypeId {
        let context = expected.map(|e| self.array_context(e)).unwrap_or_default();
        let is_open = self.is_open_list(array);
        let mut elements = Vec::new();
        // The elements the literal writes, with their positions.
        let mut written: Vec<(usize, &Expr)> = Vec::new();
        // Whether how many elements it has is known: a spread tuple gives its own.
        let mut counted = true;
        // Whether the last element is a list of which that is not known, the only one.
        let mut ends_open = false;
        for element in &array.elems {
            let Some(element) = element else {
                ends_open = false;
                elements.push(well_known::UNDEFINED);
                continue;
            };
            if element.spread.is_some() {
                let is_counted = self.add_spread(&element.expr, &mut elements);
                ends_open = counted && !is_counted;
                counted &= is_counted;
                continue;
            }
            ends_open = false;
            written.push((elements.len(), &element.expr));
            let part = context.at(elements.len());
            let ty = self.check_expr(&element.expr, part);
            // The `{}` of a list that tells a type parameter first takes the properties of the others.
            let ty = if is_open { ty } else { self.empty_as_object(ty, part) };
            let kept = part.is_some_and(|part| self.context_keeps(part, ty));
            elements.push(if kept { ty } else { self.widen_value(&element.expr, ty) });
        }
        let own: Vec<TypeId> = written.iter().map(|(place, _)| elements[*place]).collect();
        if let Some(ty) = self.literal_that_spreads(array, &own, expected) {
            return ty;
        }
        // A list spread at the end is the rest of the tuple.
        if context.tuple.is_some() && (counted || ends_open) {
            return self.types.tuple(elements, false, TupleShape { rest: ends_open, ..TupleShape::default() });
        }
        let values: Vec<(&Expr, TypeId)> = written.iter().map(|(place, expr)| (*expr, elements[*place])).collect();
        // An `Iterable` is no type that its own elements could be, and that of its elements is.
        let joined = self.join_types(&values, context.element.or(expected));
        let joined = if is_open { self.join_open(&values, joined, context.element) } else { joined };
        for ((place, _), ty) in written.iter().zip(joined) {
            elements[*place] = ty;
        }
        if elements.is_empty() {
            let element = expected.and_then(|expected| self.element_beside_others(expected));
            return self.types.intern(Type::Array { element: element.unwrap_or(well_known::NEVER), readonly: false });
        }
        let is_excessive = self.check_shapes(&elements, array.span);
        let element = if is_excessive { well_known::ERROR } else { self.types.union(&elements) };
        self.types.intern(Type::Array { element, readonly: false })
    }

    /// The element of the one array type of the union `expected`, whose other members no array fits: that of `[]`, which
    /// has nothing else to tell it.
    fn element_beside_others(&mut self, expected: TypeId) -> Option<TypeId> {
        let expected = self.types.expand(expected);
        let Type::Union(members) = self.types.get(expected).clone() else { return None };
        let only = self.only_array(&members)?;
        let Type::Array { element, .. } = *self.types.get(only) else { return None };
        (!self.types.mentions_param(element)).then_some(element)
    }

    /// An object literal: its properties with widened types, the properties of what it spreads, and methods and
    /// getters, checked with `this` as the literal's type.
    pub fn object_literal(&mut self, object: &ObjectLit, expected: Option<TypeId>) -> TypeId {
        if let Some(expected) = expected {
            self.ir.context(self.file, object.span, expected);
        }
        let expected = expected.map(|expected| self.context_by_members(object, expected));
        let mut properties: Vec<Property> = Vec::new();
        let mut indexed: Vec<Property> = Vec::new();
        let mut keys = WrittenKeys::default();
        // What the literal has before and in the last value spread whose properties are not known.
        let mut parts: Vec<TypeId> = Vec::new();
        for prop in &object.props {
            match prop {
                PropOrSpread::Spread(spread) => {
                    let ty = self.spread_value(spread, expected);
                    self.report_replaced(&mut keys.values, ty);
                    if self.is_spread_whole(ty) {
                        parts.push(self.types.object(std::mem::take(&mut properties), Vec::new()));
                        parts.push(ty);
                        continue;
                    }
                    // `this`, whose type is the class's own polymorphic one, keeps the members no spread copies.
                    let whole = matches!(spread.expr.as_ref(), Expr::This(_));
                    for property in self.copied_properties(ty, whole).unwrap_or_default() {
                        let property = self.over_earlier(&properties, property);
                        put(&mut properties, property);
                    }
                }
                PropOrSpread::Prop(prop) => {
                    // A computed key is read, with its value, before it is compared with the others.
                    match self.literal_property(object, prop, expected) {
                        Some(property) if is_index_key(&property.name) => indexed.push(property),
                        Some(property) => put(&mut properties, property),
                        None => {}
                    }
                    self.duplicate_key(prop, &mut keys);
                }
            }
        }
        let properties = self.with_literal_indexes(object, properties, &indexed);
        let ty = self.types.object(properties, Vec::new());
        let ty = self.with_setters(object, ty);
        let this = expected.map(|e| self.non_null(e)).filter(|e| self.is_object_context(*e)).unwrap_or(ty);
        let found = self.check_methods(object, this, expected);
        let ty = self.with_found_members(ty, &found);
        let ty = self.with_setters(object, ty);
        let read = found.into_iter().filter(|member| member.is_fresh).map(|member| (ty, member.name));
        self.declared.fresh.properties.extend(read);
        self.after_spreads(parts, ty)
    }

    /// An object literal's type with what its annotated setters take, which is also what a getter of the name without an
    /// annotation gives.
    fn with_setters(&mut self, object: &ObjectLit, ty: TypeId) -> TypeId {
        let mut properties = self.types.declared_properties(ty);
        let before = properties.clone();
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let Prop::Setter(setter) = prop.as_ref() else { continue };
            let Some(param) = written_parameter(&setter.function).filter(|p| !crate::generics::untyped(&p.pat)) else {
                continue;
            };
            let Some(name) = prop_name(&setter.key) else { continue };
            let taken = self.parameter(&param.pat, None).ty;
            let is_typed = |prop: &PropOrSpread| {
                matches!(prop, PropOrSpread::Prop(prop) if matches!(prop.as_ref(), Prop::Getter(getter)
                    if getter.function.return_type.is_some() && prop_name(&getter.key).as_ref() == Some(&name)))
            };
            let is_typed = object.props.iter().any(is_typed);
            if let Some(property) = properties.iter_mut().find(|p| p.name == name) {
                let own = if is_typed { property.ty } else { taken };
                *property = Property { ty: own, ..property.clone() }.with_setter(taken, property.access);
            } else {
                // Read, a property with a setter alone has the type the setter takes.
                let key = self.property_key(&setter.key);
                properties.push(Property { key, ..Property::new(name, taken) });
            }
        }
        if properties == before { ty } else { self.types.object(properties, Vec::new()) }
    }

    /// An object literal's type once its methods and getters are checked: each has the type its body gives it.
    fn with_found_members(&mut self, ty: TypeId, found: &[FoundMember]) -> TypeId {
        let mut properties = self.types.declared_properties(ty);
        for member in found {
            for property in properties.iter_mut().filter(|p| p.name == member.name) {
                property.ty = member.ty;
            }
        }
        self.types.object(properties, Vec::new())
    }

    /// Whether a context is an object type, whose members `this` has inside the literal.
    fn is_object_context(&mut self, context: TypeId) -> bool {
        let expanded = self.types.expand(context);
        matches!(self.types.get(expanded), Type::Object { .. })
    }

    /// The type the context gives property `name` of an object literal: the union of that property in the members
    /// of the expected type that have it.
    pub(crate) fn contextual_property(&mut self, expected: TypeId, name: &str) -> Option<TypeId> {
        let expected = self.types.expand(expected);
        let found: Vec<TypeId> =
            self.types.members(expected).into_iter().filter_map(|m| self.contextual_member(m, name)).collect();
        if found.is_empty() { None } else { Some(self.types.union(&found)) }
    }

    /// What the member `expected` of a context says of the property `name`; a mapped type that waits says it of any key.
    fn contextual_member(&mut self, expected: TypeId, name: &str) -> Option<TypeId> {
        if let Some(template) = self.types.template(expected).filter(|template| template.name.is_none()) {
            let (key, value) = (template.key, template.value);
            let name = self.types.intern(Type::StringLiteral(name.to_owned()));
            let ty = self.types.substitute(value, &[(key, name)]);
            return Some(self.settle(ty));
        }
        self.property(expected, name)
    }

    /// The members of the union `expected` that take a text where `object` has a template, and `undefined` where it leaves
    /// out an optional property that tells them apart: the others give the literal no context. All of them when none does.
    fn context_by_members(&mut self, object: &ObjectLit, expected: TypeId) -> TypeId {
        let mut members = self.types.members(expected);
        if members.len() < 2 {
            return expected;
        }
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let Prop::KeyValue(pair) = prop.as_ref() else { continue };
            let (Expr::Tpl(_), Some(name)) = (pair.value.as_ref(), prop_name(&pair.key)) else { continue };
            members.retain(|member| {
                self.contextual_property(*member, &name).is_none_or(|ty| self.assignable(well_known::STRING, ty))
            });
        }
        for name in self.telling_properties(&members) {
            let is_written = |prop: &PropOrSpread| match prop {
                PropOrSpread::Prop(prop) => written_name(prop).is_none_or(|own| own == name),
                PropOrSpread::Spread(_) => true,
            };
            if !object.props.iter().any(is_written) {
                members.retain(|member| self.may_lack(*member, &name));
            }
        }
        if members.is_empty() { expected } else { self.types.union(&members) }
    }

    /// The optional properties that tell apart the object types `members`: one of them only takes `undefined`, or a
    /// literal, for it.
    fn telling_properties(&mut self, members: &[TypeId]) -> Vec<String> {
        let mut found: Vec<Property> = Vec::new();
        for member in members {
            let member = self.types.expand(*member);
            let own = self.types.declared_properties(member);
            found.extend(own.into_iter().filter(|p| p.optional && !is_index_key(&p.name)));
        }
        let is_unit = |checker: &Self, ty: TypeId| {
            let parts = checker.types.members(ty);
            let is_literal = |part: &TypeId| {
                let literal = checker.types.get(*part);
                matches!(
                    literal,
                    Type::StringLiteral(_) | Type::NumberLiteral(_) | Type::BigIntLiteral(_) | Type::BooleanLiteral(_)
                )
            };
            matches!(ty, well_known::NEVER | well_known::UNDEFINED) || parts.iter().all(is_literal)
        };
        found.retain(|p| is_unit(self, p.ty));
        found.into_iter().map(|p| p.name).collect()
    }

    /// Whether a value of the object type `ty` may do without the property `name`.
    fn may_lack(&mut self, ty: TypeId, name: &str) -> bool {
        let opened = self.types.expand(ty);
        let own = self.types.declared_properties(opened).into_iter().find(|p| p.name == name);
        own.is_none_or(|p| p.optional || self.assignable(well_known::UNDEFINED, p.ty))
    }

    /// Whether a member of the expected type gives the property `name` literal types. Each is asked apart: `true` in one
    /// and `false` in another join in `boolean`.
    pub(crate) fn expects_literals(&mut self, expected: TypeId, name: &str, value: TypeId) -> bool {
        let expected = self.types.expand(expected);
        self.types
            .members(expected)
            .into_iter()
            .any(|member| self.property(member, name).is_some_and(|context| self.context_keeps(context, value)))
    }

    /// The name a key of an object literal gives its property: as written, or for a computed key the symbol it holds or
    /// the literal type of its expression, which is checked. The key of a method that is not a generator gives its expression a context
    /// (a `yield` there is not TS7057, as in the official compiler).
    pub(crate) fn literal_key_name(&mut self, key: &rtc_swc::ast::PropName, typed: bool) -> Option<String> {
        self.literal_key(key, typed).ok()
    }

    /// [`Self::literal_key_name`], or the type of a computed key that names no property.
    pub(crate) fn literal_key(&mut self, key: &rtc_swc::ast::PropName, typed: bool) -> Result<String, TypeId> {
        let rtc_swc::ast::PropName::Computed(computed) = key else {
            return prop_name(key).ok_or(well_known::ERROR);
        };
        self.check_symbol_key(&computed.expr, computed.span);
        if let Some(name) = prop_name(key) {
            return Ok(name);
        }
        let context = typed.then_some(well_known::STRING);
        let ty = self.check_expr(&computed.expr, context);
        self.literal_name(ty).or_else(|| self.symbol_key_name(&computed.expr)).ok_or(ty)
    }

    /// A property of an object literal; a method or getter takes its declared signature here and is checked once the
    /// literal's type is known.
    fn literal_property(&mut self, object: &ObjectLit, prop: &Prop, expected: Option<TypeId>) -> Option<Property> {
        let (name, ty) = match prop {
            Prop::KeyValue(kv) => {
                let name = match self.literal_key(&kv.key, false) {
                    Ok(name) => name,
                    Err(key) => return self.indexed_value(key, &kv.value, expected),
                };
                self.name_function(&name, kv.key.span(), &kv.value);
                // A literal stays literal where the context expects literal types of its kind.
                let contextual = expected.and_then(|e| self.contextual_property(e, &name));
                let ty = self.check_expr(&kv.value, contextual);
                let keep = expected.is_some_and(|e| self.expects_literals(e, &name, ty));
                (name, if keep { ty } else { self.widen_value(&kv.value, ty) })
            }
            Prop::Shorthand(ident) => {
                let (name, ty) = (ident.sym.to_string(), self.shorthand_type(ident));
                let keep = expected.is_some_and(|e| self.expects_literals(e, &name, ty));
                (name, if keep { ty } else { self.widen_value(&Expr::Ident(ident.clone()), ty) })
            }
            Prop::Method(method) => {
                let name = self.literal_key_name(&method.key, !method.function.is_generator)?;
                (name, self.method_type(&method.function))
            }
            Prop::Getter(getter) => return self.getter_property(object, getter),
            Prop::Setter(setter) => return self.setter_property(object, setter),
            Prop::Assign(_) => return None,
        };
        Some(Property { key: self.literal_member_key(prop), ..Property::new(name, ty) })
    }

    /// The methods and accessors of an object literal, checked with `this` as its type; what `context` expects of each
    /// gives the parameters of a method their types. What each member without a return type was found to be.
    pub(crate) fn check_methods(
        &mut self,
        object: &ObjectLit,
        this: TypeId,
        context: Option<TypeId>,
    ) -> Vec<FoundMember> {
        let methods = |prop: &PropOrSpread| matches!(prop, PropOrSpread::Prop(p) if matches!(p.as_ref(), Prop::Method(_) | Prop::Getter(_) | Prop::Setter(_)));
        if !object.props.iter().any(methods) {
            return Vec::new();
        }
        let literal = crate::late_returns::LateLiteral {
            this,
            object: std::sync::Arc::new(object.clone()),
            context,
            module: self.file,
            depth: self.scopes.len(),
        };
        self.among_properties(literal, |c| {
            c.push_this(crate::binder::ThisContext::Typed(this));
            let props = object.props.iter().filter_map(|prop| match prop {
                PropOrSpread::Prop(prop) => Some(prop),
                PropOrSpread::Spread(_) => None,
            });
            let found = props.filter_map(|prop| c.check_method_property(object, prop, this, context)).collect();
            c.pop_this();
            found
        })
    }

    /// Checks a method or an accessor of a literal, as [`Self::check_methods`] does, and gives what one without a
    /// return type was found to be.
    pub(crate) fn check_method_property(
        &mut self,
        object: &ObjectLit,
        prop: &Prop,
        this: TypeId,
        context: Option<TypeId>,
    ) -> Option<FoundMember> {
        match prop {
            Prop::Method(method) => {
                let reported = self.diagnostics.len();
                let ty = self.check_literal_method(method, context);
                let name = prop_name(&method.key).filter(|_| method.function.return_type.is_none())?;
                let key = method.key.span();
                self.name_place(&name, key, key);
                self.check_own_result(key, ty, reported);
                Some(FoundMember { name, key, ty, is_fresh: false })
            }
            Prop::Getter(getter) => {
                self.check_accessor_this(&getter.function);
                let body = getter.function.body.as_ref().map(|b| Body::Block(&b.stmts));
                self.declared.members.of_value = true;
                let annotation = getter_annotation(object, getter);
                let own = self.declared_this(&getter.function);
                self.push_this(crate::binder::ThisContext::Typed(own.unwrap_or(this)));
                let ty = self.check_callable(&[], body, annotation, None);
                self.pop_this();
                let name = prop_name(&getter.key).filter(|_| annotation.is_none())?;
                let signature = self.first_signature(ty)?;
                Some(FoundMember { name, key: getter.key.span(), ty: signature.ret, is_fresh: signature.is_fresh })
            }
            Prop::Setter(setter) => {
                let has_getter = object.props.iter().any(|p| is_getter_of(p, &setter.key));
                let own = self.declared_this(&setter.function);
                self.push_this(crate::binder::ThisContext::Typed(own.unwrap_or(this)));
                self.check_literal_setter(setter, has_getter.then_some(this));
                self.pop_this();
                None
            }
            _ => None,
        }
    }

    /// The body of a method of an object literal, with the parameters its context gives; its type.
    fn check_literal_method(&mut self, method: &rtc_swc::ast::MethodProp, context: Option<TypeId>) -> TypeId {
        let function = &method.function;
        let expected = prop_name(&method.key).and_then(|name| self.contextual_property(context?, &name));
        let required = crate::check_expr::required_parameters(function.params.iter().map(|p| &p.pat));
        let contextual = expected.and_then(|e| self.contextual_signature(e, required));
        let body = function.body.as_ref().map(|b| b.stmts.as_slice());
        let ty = self.with_type_params(function.type_params.as_deref(), |c| {
            c.function_kind = crate::lib_types::FunctionKind {
                is_async: function.is_async,
                is_generator: function.is_generator,
                is_expression: true,
            };
            let this = c.declared_this(function).or_else(|| c.contextual_this(function, contextual.as_ref()));
            // Without one of its own it is the object, which is there already.
            if let Some(this) = this {
                c.push_this(crate::binder::ThisContext::Typed(this));
            }
            let ty = c.check_function(&function.params, body, function.return_type.as_deref(), contextual.as_ref());
            if this.is_some() {
                c.pop_this();
            }
            c.record_generator(function, ty);
            c.with_receiver(ty, this)
        });
        let ids = self.type_param_list(function.type_params.as_deref());
        let ty = self.generic_signature(ty, ids);
        if function.is_async || function.is_generator {
            self.ir.coroutine(self.file, function.span, ty);
        }
        ty
    }

    /// A setter of an object literal: its parameter has the type of the property of `this`, which a getter of the same
    /// name gives; without one it needs a type of its own (TS7032).
    fn check_literal_setter(&mut self, setter: &rtc_swc::ast::SetterProp, this: Option<TypeId>) {
        let function = &setter.function;
        self.check_accessor_this(function);
        self.check_setter_returns(function, setter.key.span());
        let body = function.body.as_ref().map(|b| b.stmts.as_slice());
        let property = this.zip(prop_name(&setter.key)).and_then(|(this, name)| self.own_property(this, &name));
        let contextual = property.map(|ty| {
            Signature::new(
                vec![Parameter { name: "value".to_owned(), ty, optional: false, rest: false }],
                well_known::VOID,
            )
        });
        self.declared.members.of_value = true;
        self.check_function(&function.params, body, None, contextual.as_ref());
        if this.is_none()
            && let Some(name) = self.key_text(&setter.key)
        {
            self.check_setter_type(function.params.first().map(|p| &p.pat), &name, setter.key.span());
        }
    }

    /// The members of an object literal whose bodies return what the target does not take, at their names.
    pub(crate) fn check_method_returns(&mut self, found: &[FoundMember], properties: &[Property]) {
        for member in found {
            let Some(wanted) = properties.iter().find(|p| p.name == member.name) else { continue };
            let returns = |ty: TypeId, checker: &Self| match checker.types.get(ty) {
                Type::Object { calls, .. } => calls.first().map(|call| call.ret),
                _ => None,
            };
            self.record_lost(member.key, member.ty, wanted.ty);
            // What the parameters break was reported from the declaration.
            let known = returns(member.ty, self).is_none_or(|ret| ret != well_known::ERROR);
            let at_key = |d: &crate::Diagnostic| d.start == crate::binder::offset(member.key.lo);
            if known && !self.assignable(member.ty, wanted.ty) && !self.diagnostics.iter().any(at_key) {
                let message = self.not_assignable(member.ty, wanted.ty, false);
                self.report(codes::NOT_ASSIGNABLE, member.key, message);
            }
        }
    }

    /// The type an argument meets at `param`: the parameter's, or the element of a rest parameter.
    pub(crate) fn param_target(&mut self, param: Option<&Parameter>) -> TypeId {
        match param {
            Some(p) if p.rest => self.element_of(p.ty),
            Some(p) => p.ty,
            None => well_known::ERROR,
        }
    }
}

/// Adds a property to those of a literal. One of a name already there takes its place, as in the object.
fn put(properties: &mut Vec<Property>, property: Property) {
    match properties.iter_mut().find(|p| p.name == property.name) {
        Some(before) => *before = property,
        None => properties.push(property),
    }
}

/// The name a property of an object literal is written with; none for a computed one.
fn written_name(prop: &Prop) -> Option<String> {
    match prop {
        Prop::Shorthand(ident) => Some(ident.sym.to_string()),
        Prop::KeyValue(pair) => prop_name(&pair.key),
        Prop::Assign(assign) => Some(assign.key.sym.to_string()),
        Prop::Getter(getter) => prop_name(&getter.key),
        Prop::Setter(setter) => prop_name(&setter.key),
        Prop::Method(method) => prop_name(&method.key),
    }
}
