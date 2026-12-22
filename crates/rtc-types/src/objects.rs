//! Object and array literals (007 T005, T006): their types with the context's help, spreads, methods and getters
//! whose `this` is the literal, and calls that spread an array into a rest parameter.

use rtc_swc::ast::{ArrayLit, Expr, ExprOrSpread, ObjectLit, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::check_decl::Body;
use crate::classes::prop_name;
use crate::codes;
use crate::intern::{Parameter, Property, Signature, Type, TypeId, well_known};
use crate::tuples::TupleShape;

/// A method or a getter of an object literal without a return type, with what its body gives it.
pub(crate) struct FoundMember {
    name: String,
    key: Span,
    pub ty: TypeId,
}

impl Checker {
    /// An array literal: a tuple where the context expects one, otherwise an array of the widened element types;
    /// a spread adds the elements of what it spreads.
    pub fn array_literal(&mut self, array: &ArrayLit, expected: Option<TypeId>) -> TypeId {
        let context = expected.map(|e| self.array_context(e)).unwrap_or_default();
        let mut elements = Vec::new();
        let mut spread = false;
        for (i, element) in array.elems.iter().enumerate() {
            let Some(element) = element else { continue };
            if element.spread.is_some() {
                spread = true;
                let iterated = self.check_expr(&element.expr, None);
                self.check_iterated(iterated, element.expr.span(), false);
                let element = self.element_of(iterated);
                elements.push(self.types.widen(element));
                continue;
            }
            let part = context.at(i);
            let ty = self.check_expr(&element.expr, part);
            let kept = part.is_some_and(|part| self.context_keeps(part, ty));
            elements.push(if kept { ty } else { self.types.widen(ty) });
        }
        if context.tuple.is_some() && !spread {
            return self.types.tuple(elements, false, TupleShape::default());
        }
        self.type_empty_elements(array, &mut elements);
        let element = if elements.is_empty() { well_known::NEVER } else { self.types.union(&elements) };
        self.types.intern(Type::Array { element, readonly: false })
    }

    /// Gives each `[]` of `[[1], []]` the type of an array beside it: `never[]` is a subtype of any of them.
    fn type_empty_elements(&mut self, array: &ArrayLit, elements: &mut [TypeId]) {
        let is_empty = |types: &crate::intern::Interner, ty: TypeId| matches!(types.get(ty), Type::Array { element, .. } if *element == well_known::NEVER);
        let other = elements
            .iter()
            .copied()
            .find(|ty| matches!(self.types.get(*ty), Type::Array { .. }) && !is_empty(&self.types, *ty));
        let Some(other) = other else { return };
        for (item, ty) in array.elems.iter().flatten().zip(elements) {
            if is_empty(&self.types, *ty) {
                *ty = other;
                if item.spread.is_none() {
                    self.ir.expression(self.file, &item.expr, other);
                }
            }
        }
    }

    /// An object literal: its properties with widened types, the properties of what it spreads, and methods and
    /// getters, checked with `this` as the literal's type.
    pub fn object_literal(&mut self, object: &ObjectLit, expected: Option<TypeId>) -> TypeId {
        let mut properties: Vec<Property> = Vec::new();
        let put = |properties: &mut Vec<Property>, property: Property| {
            properties.retain(|p| p.name != property.name);
            properties.push(property);
        };
        // The keys written so far: a second one of a name is TS1117.
        let mut keys: Vec<String> = Vec::new();
        for prop in &object.props {
            match prop {
                PropOrSpread::Spread(spread) => {
                    let ty = self.check_expr(&spread.expr, None);
                    let ty = self.receiver(ty);
                    // Only an object spreads into an object literal (TS2698); `null` and `undefined` spread nothing.
                    let nullish = |t: &TypeId| *t == well_known::NULL || *t == well_known::UNDEFINED;
                    let members = self.types.members(ty);
                    if ty != well_known::ERROR && !members.iter().all(nullish) && self.is_primitive(ty) {
                        let message = "Spread types may only be created from object types.".to_owned();
                        let at = Span { lo: spread.dot3_token.lo, hi: spread.expr.span().hi };
                        self.report_official(2698, at, message);
                    }
                    // A spread copies own properties: an instance's methods and accessors stay on its prototype.
                    if matches!(self.types.get(ty), Type::Object { .. }) {
                        // Private and protected members are not copied either; `this`, whose type is the class's
                        // own polymorphic one, keeps them all.
                        let whole = matches!(spread.expr.as_ref(), Expr::This(_));
                        for property in self.types.declared_properties(ty) {
                            let public = property.access == crate::intern::Access::Public;
                            let copied = whole || (public && !property.on_prototype);
                            if copied && property.name != crate::inferred_members::CLASS {
                                put(&mut properties, property);
                            }
                        }
                    }
                }
                PropOrSpread::Prop(prop) => {
                    // A computed key is read, with its value, before it is compared with the others.
                    if let Some(property) = self.literal_property(prop, expected) {
                        put(&mut properties, property);
                    }
                    self.duplicate_key(prop, &mut keys);
                }
            }
        }
        let ty = self.types.object(properties, Vec::new());
        let this = expected.map(|e| self.non_null(e)).filter(|e| self.is_object_context(*e)).unwrap_or(ty);
        let found = self.check_methods(object, this, expected);
        self.with_found_members(ty, &found)
    }

    /// A property of an object literal; a method or getter takes its declared signature here and is checked once the
    /// literal's type is known.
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

    /// TS1117 at a key that an earlier property of the literal has; a getter and a setter of one name are one
    /// property.
    fn duplicate_key(&mut self, prop: &Prop, keys: &mut Vec<String>) {
        let (name, span) = match prop {
            Prop::KeyValue(kv) => (self.written_key(&kv.key), kv.key.span()),
            Prop::Shorthand(ident) => (Some(ident.sym.to_string()), ident.span),
            Prop::Method(m) => (self.written_key(&m.key), m.key.span()),
            Prop::Assign(_) | Prop::Getter(_) | Prop::Setter(_) => return,
        };
        let Some(name) = name else { return };
        if keys.contains(&name) {
            let message = "An object literal cannot have multiple properties with the same name.".to_owned();
            self.report_numbered(codes::DUPLICATE, 1117, span, message);
        } else {
            keys.push(name);
        }
    }

    /// The name a key gives its property, through the constant a computed one reads: a literal, a member of an enum or
    /// a symbol of its own.
    fn written_key(&self, key: &rtc_swc::ast::PropName) -> Option<String> {
        let rtc_swc::ast::PropName::Computed(computed) = key else { return prop_name(key) };
        if let Some(name) = literal_key(key).or_else(|| self.symbol_key_name(&computed.expr)) {
            return Some(name);
        }
        let ty = self.ir.type_of(self.file, &computed.expr)?;
        let value = match self.types.get(ty) {
            Type::EnumMember { value, .. } => *value,
            _ => ty,
        };
        match self.types.get(value) {
            Type::StringLiteral(text) => Some(text.clone()),
            Type::NumberLiteral(bits) => Some(f64::from_bits(*bits).to_string()),
            _ => None,
        }
    }

    /// The type the context gives property `name` of an object literal: the union of that property in the members
    /// of the expected type that have it.
    pub(crate) fn contextual_property(&mut self, expected: TypeId, name: &str) -> Option<TypeId> {
        let expected = self.types.expand(expected);
        let found: Vec<TypeId> =
            self.types.members(expected).into_iter().filter_map(|m| self.property(m, name)).collect();
        if found.is_empty() { None } else { Some(self.types.union(&found)) }
    }

    /// Whether a member of the expected type gives the property `name` literal types. Each is asked apart: `true` in one
    /// and `false` in another join in `boolean`.
    fn expects_literals(&mut self, expected: TypeId, name: &str) -> bool {
        let expected = self.types.expand(expected);
        let is_literal = |c: &Self, ty: TypeId| match c.types.get(ty) {
            Type::StringLiteral(_) | Type::NumberLiteral(_) | Type::BooleanLiteral(_) => true,
            Type::Param(param) => c.types.constraint(*param).is_some_and(|bound| c.keeps_literals(bound)),
            _ => false,
        };
        self.types.members(expected).into_iter().any(|member| {
            let found = self.property(member, name);
            found.is_some_and(|ty| self.types.members(ty).iter().any(|m| is_literal(self, *m)))
        })
    }

    /// The name a key of an object literal gives its property: as written, or for a computed key the symbol it holds or
    /// the literal type of its expression, which is checked. The key of a method that is not a generator gives its expression a context
    /// (a `yield` there is not TS7057, as in the official compiler).
    pub(crate) fn literal_key_name(&mut self, key: &rtc_swc::ast::PropName, typed: bool) -> Option<String> {
        let rtc_swc::ast::PropName::Computed(computed) = key else { return prop_name(key) };
        self.check_symbol_key(&computed.expr, computed.span);
        if let Some(name) = prop_name(key) {
            return Some(name);
        }
        let context = typed.then_some(well_known::STRING);
        let ty = self.check_expr(&computed.expr, context);
        self.literal_name(ty).or_else(|| self.symbol_key_name(&computed.expr))
    }

    fn literal_property(&mut self, prop: &Prop, expected: Option<TypeId>) -> Option<Property> {
        let (name, ty) = match prop {
            Prop::KeyValue(kv) => {
                let Some(name) = self.literal_key_name(&kv.key, false) else {
                    // A key whose value is not known names no property; its value is still checked.
                    self.check_expr(&kv.value, None);
                    return None;
                };
                self.name_function(&name, kv.key.span(), &kv.value);
                // A literal stays literal where the context expects literal types of its kind.
                let contextual = expected.and_then(|e| self.contextual_property(e, &name));
                let ty = self.check_expr(&kv.value, contextual);
                let keep = expected.is_some_and(|e| self.expects_literals(e, &name));
                (name, if keep { ty } else { self.widen_value(&kv.value, ty) })
            }
            Prop::Shorthand(ident) => {
                let ty = self.read_name(ident);
                (ident.sym.to_string(), self.widen_value(&Expr::Ident(ident.clone()), ty))
            }
            Prop::Method(method) => {
                let name = self.literal_key_name(&method.key, !method.function.is_generator)?;
                (name, self.method_type(&method.function))
            }
            Prop::Getter(getter) => {
                let ty = getter.function.return_type.as_ref().map_or(well_known::ERROR, |t| self.resolve(&t.type_ann));
                (prop_name(&getter.key)?, ty)
            }
            _ => return None,
        };
        Some(Property {
            name,
            ty,
            optional: false,
            readonly: false,
            access: crate::intern::Access::Public,
            on_prototype: false,
        })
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
            object: std::rc::Rc::new(object.clone()),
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
                Some(FoundMember { name, key, ty })
            }
            Prop::Getter(getter) => {
                self.check_accessor_this(&getter.function);
                let body = getter.function.body.as_ref().map(|b| Body::Block(&b.stmts));
                let ty = self.check_callable(&[], body, getter.function.return_type.as_deref(), None);
                let name = prop_name(&getter.key).filter(|_| getter.function.return_type.is_none())?;
                let ty = self.first_signature(ty)?.ret;
                Some(FoundMember { name, key: getter.key.span(), ty })
            }
            Prop::Setter(setter) => {
                let has_getter = object.props.iter().any(|p| is_getter_of(p, &setter.key));
                self.check_literal_setter(setter, has_getter.then_some(this));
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
            let ty = c.check_function(&function.params, body, function.return_type.as_deref(), contextual.as_ref());
            let this = c.declared_this(function);
            c.with_receiver(ty, this)
        });
        let ids = self.type_param_list(function.type_params.as_deref());
        self.generic_signature(ty, ids)
    }

    /// A setter of an object literal: its parameter has the type of the property of `this`, which a getter of the same
    /// name gives; without one it needs a type of its own (TS7032).
    fn check_literal_setter(&mut self, setter: &rtc_swc::ast::SetterProp, this: Option<TypeId>) {
        let function = &setter.function;
        self.check_accessor_this(function);
        let body = function.body.as_ref().map(|b| b.stmts.as_slice());
        let property = this.zip(prop_name(&setter.key)).and_then(|(this, name)| self.own_property(this, &name));
        let contextual = property.map(|ty| {
            Signature::new(
                vec![Parameter { name: "value".to_owned(), ty, optional: false, rest: false }],
                well_known::VOID,
            )
        });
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
            // What the parameters break was reported from the declaration.
            let known = returns(member.ty, self).is_none_or(|ret| ret != well_known::ERROR);
            let at_key = |d: &crate::Diagnostic| d.start == crate::binder::offset(member.key.lo);
            if known && !self.assignable(member.ty, wanted.ty) && !self.diagnostics.iter().any(at_key) {
                let message = self.not_assignable(member.ty, wanted.ty, false);
                self.report(codes::NOT_ASSIGNABLE, member.key, message);
            }
        }
    }

    /// A call that spreads arguments: each spread array must reach a rest parameter (TS2556 otherwise), and its
    /// elements must fit the rest parameter's elements.
    pub fn spread_call(&mut self, signature: &Signature, args: &[ExprOrSpread]) -> TypeId {
        // The position of the next argument: a spread array literal takes one per element.
        let mut position = 0;
        for arg in args {
            let param = |at: usize| signature.params.get(at).or_else(|| signature.params.last().filter(|p| p.rest));
            let Some(spread_at) = arg.spread else {
                let target = self.param_target(param(position));
                self.check_against(&arg.expr, target, arg.expr.span(), true);
                position += 1;
                continue;
            };
            // `...[a, b]` passes its elements one by one, as a tuple would.
            if let Expr::Array(array) = arg.expr.as_ref()
                && array.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none()))
            {
                let at = Span { lo: spread_at.lo, hi: arg.expr.span().hi };
                for element in array.elems.iter().flatten() {
                    let ty = self.check_expr(&element.expr, None);
                    let target = self.param_target(param(position));
                    if !self.assignable(ty, target) {
                        let message = self.not_assignable(ty, target, true);
                        self.report(codes::NOT_ASSIGNABLE, at, message);
                    }
                    position += 1;
                }
                continue;
            }
            let spread = self.check_expr(&arg.expr, None);
            // The official compiler reports a spread argument from its `...`.
            let at = Span { lo: spread_at.lo, hi: arg.expr.span().hi };
            match param(position) {
                Some(p) if p.rest => {
                    self.check_iterated(spread, arg.expr.span(), false);
                    let (source, target) = (self.element_of(spread), self.element_of(p.ty));
                    if !self.assignable(source, target) {
                        let (s, t) = (self.types.display(spread), self.types.display(p.ty));
                        let message = format!("Argument of type '{s}' is not assignable to parameter of type '{t}'.");
                        self.report(codes::NOT_ASSIGNABLE, at, message);
                    }
                }
                _ => {
                    let message = "A spread argument must either have a tuple type or be passed to a rest parameter.";
                    self.report_official(2556, at, message.to_owned());
                }
            }
            position += 1;
        }
        signature.ret
    }

    /// The type an argument meets at `param`: the parameter's, or the element of a rest parameter.
    fn param_target(&mut self, param: Option<&Parameter>) -> TypeId {
        match param {
            Some(p) if p.rest => self.element_of(p.ty),
            Some(p) => p.ty,
            None => well_known::ERROR,
        }
    }
}

/// The name a key gives its property, a computed key of a literal included: `[1]` and `[+1]` name `1`, `[-1]` names
/// `-1`, `["a"]` names `a`, as the official compiler reads them for duplicates.
fn literal_key(key: &rtc_swc::ast::PropName) -> Option<String> {
    let rtc_swc::ast::PropName::Computed(computed) = key else { return prop_name(key) };
    match computed.expr.as_ref() {
        Expr::Lit(rtc_swc::ast::Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        Expr::Lit(rtc_swc::ast::Lit::Num(n)) => Some(n.value.to_string()),
        Expr::Unary(unary) => match (unary.op, unary.arg.as_ref()) {
            (rtc_swc::ast::UnaryOp::Plus, Expr::Lit(rtc_swc::ast::Lit::Num(n))) => Some(n.value.to_string()),
            (rtc_swc::ast::UnaryOp::Minus, Expr::Lit(rtc_swc::ast::Lit::Num(n))) => Some((-n.value).to_string()),
            _ => None,
        },
        _ => prop_name(key),
    }
}

/// Whether a member of an object literal is the getter of the property `key` names.
fn is_getter_of(member: &PropOrSpread, key: &rtc_swc::ast::PropName) -> bool {
    let PropOrSpread::Prop(member) = member else { return false };
    matches!(member.as_ref(), Prop::Getter(getter) if prop_name(&getter.key).is_some_and(|name| prop_name(key) == Some(name)))
}
