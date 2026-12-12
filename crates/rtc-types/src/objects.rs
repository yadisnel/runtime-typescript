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
                    // Only an object spreads into an object literal (TS2698); `null` and `undefined` spread nothing.
                    let nullish = |t: &TypeId| *t == well_known::NULL || *t == well_known::UNDEFINED;
                    let members = self.types.members(ty);
                    if ty != well_known::ERROR && !members.iter().all(nullish) && self.is_primitive(ty) {
                        let message = "Spread types may only be created from object types.".to_owned();
                        let at = Span { lo: spread.dot3_token.lo, hi: spread.expr.span().hi };
                        self.report_official(2698, at, message);
                    }
                    // A spread copies own properties: an instance's methods and accessors stay on its prototype.
                    let prototype = self.classes.iter().find(|c| c.instance == ty).map(|c| c.prototype_members.clone());
                    if let Type::Object { properties: spread_props, .. } = self.types.get(ty).clone() {
                        // Private and protected members are not copied either; `this`, whose type is the class's
                        // own polymorphic one, keeps them all.
                        let whole = matches!(spread.expr.as_ref(), Expr::This(_));
                        for property in spread_props {
                            let public = property.access == crate::intern::Access::Public;
                            let own = prototype.as_ref().is_none_or(|names| !names.contains(&property.name));
                            if whole || (public && own) {
                                put(&mut properties, property);
                            }
                        }
                    }
                }
                PropOrSpread::Prop(prop) => {
                    self.duplicate_key(prop, &mut keys);
                    if let Some(property) = self.literal_property(prop, expected) {
                        put(&mut properties, property);
                    }
                }
            }
        }
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        let ty = self.types.intern(Type::Object { properties, calls: Vec::new() });
        self.check_methods(object, ty);
        ty
    }

    /// A property of an object literal; a method or getter takes its declared signature here and is checked once the
    /// literal's type is known.
    /// TS1117 at a key that an earlier property of the literal has; a getter and a setter of one name are one
    /// property.
    fn duplicate_key(&mut self, prop: &Prop, keys: &mut Vec<String>) {
        let (name, span) = match prop {
            Prop::KeyValue(kv) => (literal_key(&kv.key), kv.key.span()),
            Prop::Shorthand(ident) => (Some(ident.sym.to_string()), ident.span),
            Prop::Method(m) => (literal_key(&m.key), m.key.span()),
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

    /// The type the context gives property `name` of an object literal: the union of that property in the members
    /// of the expected type that have it.
    fn contextual_property(&mut self, expected: TypeId, name: &str) -> Option<TypeId> {
        let found: Vec<TypeId> =
            self.types.members(expected).into_iter().filter_map(|m| self.property(m, name)).collect();
        if found.is_empty() { None } else { Some(self.types.union(&found)) }
    }

    /// The name a key of an object literal gives its property: as written, or for a computed key the literal type of
    /// its expression, which is checked. The key of a method that is not a generator gives its expression a context
    /// (a `yield` there is not TS7057, as in the official compiler).
    fn literal_key_name(&mut self, key: &rtc_swc::ast::PropName, typed: bool) -> Option<String> {
        let rtc_swc::ast::PropName::Computed(computed) = key else { return prop_name(key) };
        if let Some(name) = prop_name(key) {
            return Some(name);
        }
        let context = typed.then_some(well_known::STRING);
        let ty = self.check_expr(&computed.expr, context);
        match self.types.get(ty) {
            Type::StringLiteral(text) => Some(text.clone()),
            Type::NumberLiteral(bits) => Some(f64::from_bits(*bits).to_string()),
            _ => None,
        }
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
                (name, if keep { ty } else { self.types.widen(ty) })
            }
            Prop::Shorthand(ident) => {
                let ty = self.read_name(ident);
                (ident.sym.to_string(), self.types.widen(ty))
            }
            Prop::Method(method) => {
                let name = self.literal_key_name(&method.key, !method.function.is_generator)?;
                (name, self.declared_signature(&method.function))
            }
            Prop::Getter(getter) => {
                let ty = getter.function.return_type.as_ref().map_or(well_known::ERROR, |t| self.resolve(&t.type_ann));
                (prop_name(&getter.key)?, ty)
            }
            _ => return None,
        };
        Some(Property { name, ty, optional: false, readonly: false, access: crate::intern::Access::Public })
    }

    pub(crate) fn check_methods(&mut self, object: &ObjectLit, this: TypeId) {
        self.push_this(crate::binder::ThisContext::Typed(this));
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            match prop.as_ref() {
                Prop::Method(method) => {
                    let function = &method.function;
                    let body = function.body.as_ref().map(|b| b.stmts.as_slice());
                    self.with_type_params(function.type_params.as_deref(), |c| {
                        c.function_kind = crate::lib_types::FunctionKind {
                            is_async: function.is_async,
                            is_generator: function.is_generator,
                            is_expression: false,
                        };
                        c.check_function(&function.params, body, function.return_type.as_deref(), None);
                    });
                }
                Prop::Getter(getter) => {
                    self.check_accessor_this(&getter.function);
                    let body = getter.function.body.as_ref().map(|b| Body::Block(&b.stmts));
                    self.check_callable(&[], body, getter.function.return_type.as_deref(), None);
                }
                // A setter's parameter has the type of the property, which a getter of the same name gives.
                Prop::Setter(setter) => {
                    let function = &setter.function;
                    self.check_accessor_this(function);
                    let body = function.body.as_ref().map(|b| b.stmts.as_slice());
                    let property = prop_name(&setter.key).and_then(|name| self.own_property(this, &name));
                    let contextual = property.map(|ty| Signature {
                        params: vec![Parameter { name: "value".to_owned(), ty, optional: false, rest: false }],
                        ret: well_known::VOID,
                        type_params: Vec::new(),
                        predicate: None,
                    });
                    self.check_function(&function.params, body, None, contextual.as_ref());
                }
                _ => {}
            }
        }
        self.pop_this();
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
