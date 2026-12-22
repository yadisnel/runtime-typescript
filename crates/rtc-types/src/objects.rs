//! Object and array literals (007 T005, T006): their types with the context's help, spreads, methods and getters
//! whose `this` is the literal, and calls that spread an array into a rest parameter.

use rtc_swc::ast::{ArrayLit, Expr, ExprOrSpread, ObjectLit, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::check_decl::Body;
use crate::classes::prop_name;
use crate::codes;
use crate::intern::{Parameter, Property, Signature, Type, TypeId, well_known};

impl Checker {
    /// An array literal: a tuple where the context expects one, otherwise an array of the widened element types;
    /// a spread adds the elements of what it spreads.
    pub fn array_literal(&mut self, array: &ArrayLit, expected: Option<TypeId>) -> TypeId {
        let tuple_context = expected.and_then(|e| match self.types.get(e) {
            Type::Tuple { elements, .. } => Some(elements.clone()),
            _ => None,
        });
        let element_context = expected.and_then(|e| match self.types.get(e) {
            Type::Array { element, .. } => Some(*element),
            _ => None,
        });
        let mut elements = Vec::new();
        let mut spread = false;
        for (i, element) in array.elems.iter().enumerate() {
            let Some(element) = element else { continue };
            if element.spread.is_some() {
                spread = true;
                let iterated = self.check_expr(&element.expr, None);
                self.check_iterated(iterated, element.expr.span(), false);
                elements.push(self.element_of(iterated));
                continue;
            }
            let context = tuple_context.as_ref().and_then(|t| t.get(i).copied()).or(element_context);
            elements.push(self.check_expr(&element.expr, context));
        }
        if tuple_context.is_some() && !spread {
            return self.types.intern(Type::Tuple { elements, readonly: false });
        }
        let widened: Vec<TypeId> = elements.iter().map(|e| self.types.widen(*e)).collect();
        let element = if widened.is_empty() { well_known::NEVER } else { self.types.union(&widened) };
        self.types.intern(Type::Array { element, readonly: false })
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
                            if copied && property.name != crate::library::CLASS {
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
        let inferred = self.check_methods(object, ty, expected, false);
        if inferred.is_empty() {
            return ty;
        }
        // The methods without a return type give what their bodies return.
        let mut properties = self.types.declared_properties(ty);
        for (name, method) in inferred {
            if let Some(property) = properties.iter_mut().find(|p| p.name == name) {
                property.ty = method;
            }
        }
        self.types.object(properties, Vec::new())
    }

    /// A property of an object literal; a method or getter takes its declared signature here and is checked once the
    /// literal's type is known.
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
        let members = self.types.members(expected);
        // A string among them has a say too, unknown when rt does not declare the member.
        let string = members.iter().any(|m| matches!(self.types.get(*m), Type::String | Type::StringLiteral(_)));
        if string && crate::builtins::is_undeclared_string_member(name) {
            return None;
        }
        let found: Vec<TypeId> = members.into_iter().filter_map(|m| self.property(m, name)).collect();
        if found.is_empty() { None } else { Some(self.types.union(&found)) }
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
                // A literal stays literal where the context expects literal types of its kind.
                let contextual = expected.and_then(|e| self.contextual_property(e, &name));
                let ty = self.check_expr(&kv.value, contextual);
                let keep = contextual.is_some_and(|c| {
                    self.types.members(c).iter().any(|m| {
                        matches!(
                            self.types.get(*m),
                            Type::StringLiteral(_) | Type::NumberLiteral(_) | Type::BooleanLiteral(_)
                        )
                    })
                });
                (name, if keep { ty } else { self.widened_value(&kv.value, ty) })
            }
            Prop::Shorthand(ident) => {
                let ty = self.read_name(ident);
                (ident.sym.to_string(), self.widened_value(&Expr::Ident(ident.clone()), ty))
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

    /// Checks the bodies of the methods and accessors of a literal, where `this` has type `this` and the context
    /// expects `expected`; with `compared`, each must give what the property of its name takes. The types the bodies
    /// of the methods without a return type give them.
    pub(crate) fn check_methods(
        &mut self,
        object: &ObjectLit,
        this: TypeId,
        expected: Option<TypeId>,
        compared: bool,
    ) -> Vec<(String, TypeId)> {
        let methods = |prop: &PropOrSpread| matches!(prop, PropOrSpread::Prop(p) if matches!(p.as_ref(), Prop::Method(_) | Prop::Getter(_) | Prop::Setter(_)));
        if !object.props.iter().any(methods) {
            return Vec::new();
        }
        let literal = crate::late_returns::LateLiteral {
            this,
            object: std::rc::Rc::new(object.clone()),
            expected,
            compared,
            module: self.file,
            depth: self.scopes.len(),
        };
        self.among_properties(literal, |c| {
            c.push_this(crate::binder::ThisContext::Typed(this));
            let props = object.props.iter().filter_map(|prop| match prop {
                PropOrSpread::Prop(prop) => Some(prop),
                PropOrSpread::Spread(_) => None,
            });
            let inferred = props.filter_map(|prop| c.check_method_property(prop, this, expected, compared)).collect();
            c.pop_this();
            inferred
        })
    }

    /// Checks a method or an accessor of a literal, as [`Self::check_methods`] does, and gives the name and the type of
    /// one without a return type.
    pub(crate) fn check_method_property(
        &mut self,
        prop: &Prop,
        this: TypeId,
        expected: Option<TypeId>,
        compared: bool,
    ) -> Option<(String, TypeId)> {
        let wanted = |checker: &mut Self, key: &rtc_swc::ast::PropName| {
            let name = prop_name(key)?;
            expected.and_then(|expected| checker.contextual_property(expected, &name))
        };
        match prop {
            Prop::Method(method) => {
                let wanted = wanted(self, &method.key);
                let ty = self.check_method_body(&method.function, wanted);
                // What its declaration already says, a return type included, was compared with the key.
                if method.function.return_type.is_none() {
                    let declared = self.declared_signature(&method.function);
                    if let Some(wanted) = wanted.filter(|wanted| compared && self.assignable(declared, *wanted)) {
                        self.check_given(ty, wanted, method.key.span());
                    }
                    let name = prop_name(&method.key).filter(|_| method.function.type_params.is_none());
                    return name.map(|name| (name, ty));
                }
            }
            Prop::Getter(getter) => {
                self.check_accessor_this(&getter.function);
                let body = getter.function.body.as_ref().map(|b| Body::Block(&b.stmts));
                let ty = self.check_callable(&[], body, getter.function.return_type.as_deref(), None);
                let wanted = wanted(self, &getter.key).filter(|_| compared && getter.function.return_type.is_none());
                if let (Some(wanted), Some(signature)) = (wanted, self.first_signature(ty)) {
                    self.check_given(signature.ret, wanted, getter.key.span());
                }
                let name = prop_name(&getter.key).filter(|_| getter.function.return_type.is_none())?;
                return self.first_signature(ty).map(|signature| (name, signature.ret));
            }
            Prop::Setter(setter) => self.check_setter_body(setter, this),
            _ => {}
        }
        None
    }

    /// Checks a method of an object literal where the context expects `wanted`, and returns its type.
    fn check_method_body(&mut self, function: &rtc_swc::ast::Function, wanted: Option<TypeId>) -> TypeId {
        let body = function.body.as_ref().map(|b| b.stmts.as_slice());
        let contextual = wanted.and_then(|ty| self.contextual_signature(ty, function.params.len()));
        self.with_type_params(function.type_params.as_deref(), |c| {
            c.function_kind = crate::lib_types::FunctionKind {
                is_async: function.is_async,
                is_generator: function.is_generator,
                is_expression: true,
            };
            c.check_function(&function.params, body, function.return_type.as_deref(), contextual.as_ref())
        })
    }

    /// A setter's parameter has the type of the property, which a getter of the same name gives.
    fn check_setter_body(&mut self, setter: &rtc_swc::ast::SetterProp, this: TypeId) {
        let function = &setter.function;
        self.check_accessor_this(function);
        let body = function.body.as_ref().map(|b| b.stmts.as_slice());
        let property = prop_name(&setter.key).and_then(|name| self.own_property(this, &name));
        let contextual = property.map(|ty| Signature {
            params: vec![Parameter { name: "value".to_owned(), ty, optional: false, rest: false }],
            ret: well_known::VOID,
            type_params: Vec::new(),
            predicate: None,
            method: false,
            this: None,
        });
        self.check_function(&function.params, body, None, contextual.as_ref());
    }

    /// TS2322 at the key of a method or a getter whose body gives a type its property does not take.
    fn check_given(&mut self, ty: TypeId, wanted: TypeId, at: Span) {
        if !self.assignable(ty, wanted) {
            let message = self.not_assignable(ty, wanted, false);
            self.report(codes::NOT_ASSIGNABLE, at, message);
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
