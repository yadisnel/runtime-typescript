//! Checking classes: a class body with `this` its instance (or its value, in a static
//! member), field initializers against their types, `super()` in derived constructors, definite initialization of
//! fields (TS2564), `override` (TS4114, TS4113), abstract members (TS2515); and the uses: `new` (TS2511 for an
//! abstract class), statics, private and protected members (TS2341, TS2445), `this` before `super()` (TS17009).

use rtc_swc::ast::{
    Class, ClassMember, Expr, MemberExpr, MemberProp, MethodKind, ParamOrTsParamProp, Stmt, TsParamPropParam,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{Checker, ThisContext};
use crate::class_overloads::WrittenMethod;
use crate::classes::prop_name;
use crate::codes;
use crate::intern::{Access, Property, Type, TypeId, well_known};

impl Checker {
    /// Checks the body of class `id`, an expression.
    fn check_class_value(&mut self, id: u32, class: &Class, name_span: Span) {
        let outer = std::mem::replace(&mut self.declared.members.in_class_value, true);
        self.check_class_members(id, class, name_span);
        self.declared.members.in_class_value = outer;
    }

    /// Checks the body of class `id`, a declaration.
    pub(crate) fn check_class(&mut self, id: u32, class: &Class, name_span: Span) {
        let outer = std::mem::replace(&mut self.declared.members.in_class_value, false);
        self.check_class_members(id, class, name_span);
        self.declared.members.in_class_value = outer;
    }

    fn check_class_members(&mut self, id: u32, class: &Class, name_span: Span) {
        let generic = self.class_generic(id, class);
        let this = self.this_type(generic);
        self.with_type_params(class.type_params.as_deref(), |c| {
            c.with_this_type(Some(this), |c| c.check_class_body(id, class, name_span));
        });
    }

    fn check_class_body(&mut self, id: u32, class: &Class, name_span: Span) {
        self.check_type_parameters(class.type_params.as_deref());
        self.check_own_base(id, class, name_span);
        self.check_private_base(id, class);
        self.check_base_access(id, name_span);
        self.check_field_cycles(&class.body);
        self.check_constructor_overloads(&class.body);
        self.check_private_abstract(&class.body);
        self.check_accessor_visibility(&class.body);
        if let Some(parent) = &class.super_class {
            // A class extends a value: an interface of that name, with no value, is TS2689.
            match parent.as_ref() {
                Expr::Ident(base) if self.lookup(&base.sym).is_none() && self.lookup_type_name(&base.sym).is_some() => {
                    let message = format!("Cannot extend an interface '{}'. Did you mean 'implements'?", base.sym);
                    self.report_official(2689, base.span, message);
                }
                _ => {
                    let ty = self.check_expr(parent, None);
                    self.check_base_value(id, parent, ty);
                }
            }
        }
        let info = self.classes[id as usize].clone();
        // The official compiler checks the heritage before the members.
        self.check_class_heritage(id, class, name_span);
        self.check_null_base(id, class, name_span);
        self.check_decorators(id, class);
        let around = self.enter_field_class();
        self.class_stack.push(id);
        let computed_name_of = self.computed_name_of.take();
        self.check_duplicate_members(&class.body);
        let checked = self.check_initializers_first(id, class);
        for (i, member) in class.body.iter().enumerate() {
            if !checked.contains(&i) {
                self.check_class_member(id, member, &class.body);
            }
            self.check_method_shape(member, &class.body[i + 1..], &class.body);
        }
        self.computed_name_of = computed_name_of;
        self.class_stack.pop();
        self.leave_field_class(around);
        // Once more with what the bodies of the members without a return type give; an error found twice counts once.
        self.check_class_heritage(id, class, name_span);
        if !class.is_abstract {
            let base_name = info.base.map(|b| self.classes[b as usize].name.clone()).unwrap_or_default();
            for missing in &info.abstract_members {
                let message = format!(
                    "Non-abstract class '{}' does not implement inherited abstract member '{missing}' from class '{base_name}'.",
                    info.name
                );
                self.report(codes::ABSTRACT, name_span, message);
            }
        }
        self.check_initialized(class);
    }

    /// TS2417 for a class that extends `null` when an interface of its name gives it a base type.
    fn check_null_base(&mut self, id: u32, class: &Class, name_span: Span) {
        let is_null = matches!(class.super_class.as_deref(), Some(Expr::Lit(rtc_swc::ast::Lit::Null(_))));
        if is_null && self.merged_interface_extends(id) {
            let name = &self.classes[id as usize].name;
            let message =
                format!("Class static side 'typeof {name}' incorrectly extends base class static side 'null'.");
            self.report_official(2417, name_span, message);
        }
    }

    pub(crate) fn check_class_member(&mut self, id: u32, member: &ClassMember, body: &[ClassMember]) {
        // A computed name is an expression of its own.
        let key = match member {
            ClassMember::ClassProp(p) => Some(&p.key),
            ClassMember::Method(m) => Some(&m.key),
            _ => None,
        };
        if let ClassMember::ClassProp(rtc_swc::ast::ClassProp { key: rtc_swc::ast::PropName::BigInt(name), .. }) =
            member
        {
            self.report_big_name(name.span);
        }
        if let Some(rtc_swc::ast::PropName::Computed(computed)) = key {
            // The official compiler's flow analysis does not see what a computed name assigns.
            // A computed name is evaluated outside the class: its `super` is the enclosing class's, while its
            // private names are still the class's own.
            let assigned = self.assigned_now();
            // The class's own name is not bound yet while its member names are evaluated (TS2449).
            let class_name = self.classes[id as usize].name.clone();
            let own = self.lookup(&class_name).filter(|s| self.symbols[*s].kind == crate::binder::SymbolKind::Class);
            let reached = own.map(|s| std::mem::replace(&mut self.symbols[s].reached, false));
            let outer = std::mem::replace(&mut self.computed_name_of, self.class_stack.last().copied());
            let in_name = std::mem::replace(&mut self.declared.in_computed_name, true);
            let ty = self.check_expr(&computed.expr, None);
            self.declared.in_computed_name = in_name;
            self.computed_name_of = outer;
            if let (Some(symbol), Some(reached)) = (own, reached) {
                self.symbols[symbol].reached = reached;
            }
            self.restore_assigned_now(&assigned);
            self.check_index_name(ty, computed.span);
            let is_static = matches!(member, ClassMember::ClassProp(p) if p.is_static)
                || matches!(member, ClassMember::Method(m) if m.is_static);
            if ty == well_known::STRING && !is_static && is_entity_name(&computed.expr) {
                self.declared.text_named.insert(id);
            }
            // A field's computed name is a name (`k`, `Symbol.iterator`), which the official compiler binds late, or
            // a literal; any other is TS1166, whatever its type.
            let literal = is_entity_name(&computed.expr)
                || matches!(computed.expr.as_ref(), Expr::Lit(_) | Expr::Unary(_))
                || crate::classes::template_text(&computed.expr).is_some();
            if matches!(member, ClassMember::ClassProp(_)) && !literal {
                let message = "A computed property name in a class property declaration must have a simple literal type or a 'unique symbol' type.";
                self.report_official(1166, computed.span, message.to_owned());
            }
        }
        let statics = self.static_scope(id, member);
        self.check_class_member_kind(id, member, body);
        self.check_member_cycle(id, member);
        self.static_params = statics;
    }

    /// A method, a getter or a setter of a class: a setter without an annotation takes its getter's type, and a
    /// getter without one returns what its setter's annotation takes.
    fn check_class_method(&mut self, id: u32, method: &rtc_swc::ast::ClassMethod, body: &[ClassMember]) {
        let info = self.classes[id as usize].clone();
        let marks = Marks {
            is_override: method.is_override,
            is_static: method.is_static,
            kind: MemberKind::of(method.is_abstract, self.ambient),
        };
        self.check_override(id, &method.key, marks);
        self.check_member_kind(id, method, body);
        if method.kind != MethodKind::Method {
            self.check_accessor_this(&method.function);
        }
        let this = if method.is_static { info.value } else { info.instance };
        // A setter without an annotation takes the type of its getter.
        let contextual = (method.kind == MethodKind::Setter && has_getter(method, body))
            .then(|| self.class_key_name(&method.key))
            .flatten()
            .and_then(|name| self.property(this, &name))
            .map(setter_context);
        // A getter without an annotation returns what its setter's annotation takes.
        if method.kind == MethodKind::Getter && method.function.return_type.is_none() {
            let setter = setter_annotation(method, body).map(|annotation| self.resolve(&annotation.type_ann));
            self.declared.getter_return = setter.map(|ty| (ty, method.key.span()));
        }
        self.check_accessor_shape(method);
        let ty = self.check_method(&method.function, this, contextual.as_ref(), method.kind);
        self.declared.getter_return = None;
        self.record_implementation(&method.function, WrittenMethod::of_method(method).has_overloads(body), ty);
        self.record_inferred_member(id, method, ty);
    }

    /// Records the type `ty` of the method `function` when it implements the signatures of other declarations.
    fn record_implementation(&mut self, function: &rtc_swc::ast::Function, has_overloads: bool, ty: TypeId) {
        if function.body.is_some() && has_overloads {
            let ids = self.type_param_list(function.type_params.as_deref());
            let ty = self.generic_signature(ty, ids);
            self.ir.implementation(self.file, function.span, ty);
        }
    }

    /// Keeps the type the body of a method or a getter without a return type gives it, for the reads after it.
    fn record_inferred_member(&mut self, id: u32, method: &rtc_swc::ast::ClassMethod, ty: TypeId) {
        if !infers_return(&method.function, method.kind) {
            return;
        }
        let Some(name) = self.class_key_name(&method.key) else { return };
        // The implementation of overloads says nothing of what a call returns.
        if self.ir.is_implementation(self.file, method.function.span) {
            return;
        }
        self.record_inferred_type(id, (method.is_static, name), &method.function, method.kind, ty);
    }

    /// Keeps `ty`, the type the body of `function` gives it, for the member of class `id` that is static or not and has
    /// the name `member` says.
    fn record_inferred_type(
        &mut self,
        id: u32,
        (is_static, name): (bool, String),
        function: &rtc_swc::ast::Function,
        kind: MethodKind,
        ty: TypeId,
    ) {
        let ty = if kind == MethodKind::Getter {
            let signature = self.first_signature(ty);
            if signature.as_ref().is_some_and(|s| s.is_fresh) {
                self.declared.fresh.members.insert((id, is_static, name.clone()));
            }
            signature.map_or(well_known::ERROR, |s| s.ret)
        } else {
            let ty = self.with_type_params(function.type_params.as_deref(), |c| {
                let this = c.declared_this(function);
                c.with_receiver(ty, this)
            });
            let ids = self.type_param_list(function.type_params.as_deref());
            self.generic_signature(ty, ids)
        };
        let what = crate::late_returns::Inferred::Member(id, is_static, name.clone());
        let ty = self.settled(&what, ty, kind != MethodKind::Getter);
        self.declared.inferred_members.insert((id, is_static, name), ty);
    }

    /// TS2675 for a class that extends one whose constructor is private.
    fn check_private_base(&mut self, id: u32, class: &Class) {
        let Some(base) = self.classes[id as usize].base else { return };
        let Some(parent) = &class.super_class else { return };
        // Inside the base class itself its private constructor is reachable.
        let inside = self.class_stack.contains(&base);
        if !inside && self.classes[base as usize].constructor_access == Some(rtc_swc::ast::Accessibility::Private) {
            let name = self.classes[base as usize].name.clone();
            let message = format!("Cannot extend a class '{name}'. Class constructor is marked as private.");
            self.report_official(2675, parent.span(), message);
        }
    }

    /// TS1243 for a member both `private` and `abstract`, at its `abstract`.
    fn check_private_abstract(&mut self, body: &[ClassMember]) {
        for member in body {
            let (span, private, is_abstract) = match member {
                ClassMember::ClassProp(p) => (p.span, p.accessibility, p.is_abstract),
                ClassMember::Method(m) => (m.span, m.accessibility, m.is_abstract),
                _ => continue,
            };
            if !is_abstract || private != Some(rtc_swc::ast::Accessibility::Private) {
                continue;
            }
            let text = self.modules.get(self.file).map(|m| m.text.clone()).unwrap_or_default();
            let start = crate::binder::offset(span.lo) as usize;
            let Some(found) = text.get(start..).and_then(|rest| rest.find("abstract")) else { continue };
            let lo = rtc_swc::common::BytePos(span.lo.0 + u32::try_from(found).unwrap_or(0));
            let at = Span { lo, hi: lo + rtc_swc::common::BytePos(8) };
            let message = "'private' modifier cannot be used with 'abstract' modifier.".to_owned();
            self.report_official(1243, at, message);
        }
    }

    /// A parameter property named `constructor` would replace the class's constructor (TS2398).
    fn check_constructor_property_names(&mut self, constructor: &rtc_swc::ast::Constructor) {
        for param in &constructor.params {
            if let ParamOrTsParamProp::TsParamProp(prop) = param
                && let TsParamPropParam::Ident(binding) = &prop.param
                && &*binding.id.sym == "constructor"
            {
                let message = "'constructor' cannot be used as a parameter property name.".to_owned();
                self.report_official(2398, binding.id.span, message);
            }
        }
    }

    /// TS2385 at each constructor overload whose accessibility differs from its implementation's.
    fn check_constructor_overloads(&mut self, body: &[ClassMember]) {
        let constructors: Vec<&rtc_swc::ast::Constructor> = body
            .iter()
            .filter_map(|m| match m {
                ClassMember::Constructor(c) => Some(c),
                _ => None,
            })
            .collect();
        let Some(implementation) = constructors.iter().find(|c| c.body.is_some()) else { return };
        let public = |a: Option<rtc_swc::ast::Accessibility>| a.unwrap_or(rtc_swc::ast::Accessibility::Public);
        for overload in constructors.iter().filter(|c| c.body.is_none()) {
            if public(overload.accessibility) != public(implementation.accessibility) {
                let message = "Overload signatures must all be public, private or protected.".to_owned();
                self.report_official(2385, overload.span, message);
            }
        }
    }

    /// TS2506 for a class whose base classes lead back to it.
    fn check_own_base(&mut self, id: u32, class: &Class, name_span: Span) {
        let mut seen = Vec::new();
        let mut current = self.classes[id as usize].base;
        // A generic class naming itself as its base is not resolved to a class: its name says it.
        let names_itself = matches!(class.super_class.as_deref(), Some(Expr::Ident(base)) if *base.sym == *self.classes[id as usize].name);
        if names_itself {
            current = Some(id);
        }
        while let Some(base) = current {
            if base == id {
                // A cycle is reported at each of its classes in the file where it is first met; a class of it in
                // another file is not reported again, as in the official compiler.
                if self.declared.cyclic_classes.get(&id).is_some_and(|file| *file != self.file) {
                    return;
                }
                let file = self.file;
                for member in seen.iter().copied().chain([id]) {
                    self.declared.cyclic_classes.entry(member).or_insert(file);
                }
                let name = self.classes[id as usize].name.clone();
                let message = format!("'{name}' is referenced directly or indirectly in its own base expression.");
                self.report_official(2506, name_span, message);
                return;
            }
            if seen.contains(&base) {
                return;
            }
            seen.push(base);
            current = self.classes[base as usize].base;
        }
    }

    /// TS2808 at a getter and its setter when the getter is less visible than the setter.
    fn check_accessor_visibility(&mut self, body: &[ClassMember]) {
        let rank = |a: Option<rtc_swc::ast::Accessibility>| match a {
            Some(rtc_swc::ast::Accessibility::Private) => 0,
            Some(rtc_swc::ast::Accessibility::Protected) => 1,
            _ => 2,
        };
        for getter in body.iter().filter_map(|m| match m {
            ClassMember::Method(g) if g.kind == MethodKind::Getter => Some(g),
            _ => None,
        }) {
            let setter = body.iter().find_map(|m| match m {
                ClassMember::Method(s)
                    if s.kind == MethodKind::Setter
                        && s.is_static == getter.is_static
                        && prop_name(&s.key) == prop_name(&getter.key) =>
                {
                    Some(s)
                }
                _ => None,
            });
            if let Some(setter) = setter
                && rank(getter.accessibility) < rank(setter.accessibility)
            {
                let message = "A get accessor must be at least as accessible as the setter.".to_owned();
                self.report_official(2808, getter.key.span(), message.clone());
                self.report_official(2808, setter.key.span(), message);
            }
        }
    }

    /// A setter's parameter may not have a default (TS1052); a getter without an annotation that returns its own
    /// value is TS7023.
    fn check_accessor_shape(&mut self, method: &rtc_swc::ast::ClassMethod) {
        if method.kind == MethodKind::Setter
            && let Some(param) = method.function.params.first()
        {
            self.check_setter_parameter(&param.pat);
            self.check_setter_returns(&method.function, method.key.span());
        }
        if method.kind == MethodKind::Setter
            && let Some(param) = method.function.params.first()
            && let rtc_swc::ast::Pat::Assign(_) = &param.pat
        {
            let message = "A 'set' accessor parameter cannot have an initializer.".to_owned();
            self.report_official(1052, method.key.span(), message);
        }
    }

    /// Checks a `#name` field, whose value gives its type when it has none written.
    fn check_private_field(&mut self, id: u32, prop: &rtc_swc::ast::PrivateProp, body: &[ClassMember]) {
        let at = prop.key.span;
        let Some(value) = &prop.value else {
            if prop.type_ann.is_none() && self.inferred_field(at).is_none() {
                let message = format!("Member '#{}' implicitly has an 'any' type.", prop.key.name);
                self.report_numbered(codes::IMPLICIT_ANY, 7008, at, message);
            }
            return;
        };
        let info = &self.classes[id as usize];
        let this = if prop.is_static { info.value } else { info.instance };
        if !prop.is_static {
            self.uninitialized_fields = fields_not_yet_initialized(at, body);
        }
        self.push_this(ThisContext::Typed(this));
        self.in_field(prop.is_static, |c| {
            if let Some(annotation) = prop.type_ann.as_deref() {
                c.check_annotated_value(annotation, value, at);
            } else {
                let ty = c.check_expr(value, None);
                let ty = if prop.readonly { ty } else { c.widen_value(value, ty) };
                let key = (id, prop.is_static, format!("#{}", prop.key.name));
                if prop.readonly {
                    c.note_field(key.clone(), value);
                }
                c.declared.inferred_members.insert(key, ty);
            }
        });
        self.pop_this();
        self.uninitialized_fields.clear();
    }

    fn check_class_member_kind(&mut self, id: u32, member: &ClassMember, body: &[ClassMember]) {
        let info = self.classes[id as usize].clone();
        match member {
            ClassMember::ClassProp(prop) => self.check_field(id, prop, body),
            ClassMember::PrivateProp(prop) => self.check_private_field(id, prop, body),
            ClassMember::AutoAccessor(accessor) => {
                self.check_class_member_kind(id, &crate::classes::accessor_field(accessor), body);
            }
            ClassMember::Method(method) => self.check_class_method(id, method, body),
            ClassMember::PrivateMethod(method) => self.check_private_method(id, method, body),
            ClassMember::Constructor(constructor) => self.check_constructor(id, constructor),
            ClassMember::StaticBlock(block) => {
                // A static block is a function of its own: a jump may not leave it (TS1107).
                let mut jumps = Vec::new();
                escaping_jumps(&block.body.stmts, &mut Vec::new(), false, &mut jumps);
                for at in jumps {
                    self.report_official(1107, at, "Jump target cannot cross function boundary.".to_owned());
                }
                self.uninitialized_fields = statics_not_yet_initialized(block.span.lo, body);
                self.push_this(ThisContext::Typed(info.value));
                self.check_body(&block.body.stmts);
                self.pop_this();
                self.uninitialized_fields.clear();
            }
            _ => {}
        }
    }

    /// Checks a `#name` method or accessor; a pair of accessors gives each other the types they lack.
    fn check_private_method(&mut self, id: u32, method: &rtc_swc::ast::PrivateMethod, body: &[ClassMember]) {
        let info = &self.classes[id as usize];
        let this = if method.is_static { info.value } else { info.instance };
        let name = format!("#{}", method.key.name);
        let other = |kind: MethodKind| {
            body.iter().find_map(|member| match member {
                ClassMember::PrivateMethod(other) if other.kind == kind && other.key.name == method.key.name => {
                    Some(other)
                }
                _ => None,
            })
        };
        let is_paired = method.kind == MethodKind::Setter && other(MethodKind::Getter).is_some();
        let contextual = is_paired.then(|| self.property(this, &name)).flatten().map(setter_context);
        if method.kind == MethodKind::Getter && method.function.return_type.is_none() {
            let annotation = other(MethodKind::Setter).and_then(|setter| taken_annotation(&setter.function));
            self.declared.getter_return =
                annotation.map(|annotation| (self.resolve(&annotation.type_ann), method.key.span));
        }
        let ty = self.check_method(&method.function, this, contextual.as_ref(), method.kind);
        self.declared.getter_return = None;
        let has_overloads = WrittenMethod::of_private(method).has_overloads(body);
        self.record_implementation(&method.function, has_overloads, ty);
        if infers_return(&method.function, method.kind) && !has_overloads {
            self.record_inferred_type(id, (method.is_static, name), &method.function, method.kind, ty);
        }
        self.check_private_setter(method, body);
    }

    /// TS7032 for a `#name` setter whose property has no type.
    fn check_private_setter(&mut self, method: &rtc_swc::ast::PrivateMethod, body: &[ClassMember]) {
        let getter = |m: &ClassMember| matches!(m, ClassMember::PrivateMethod(o) if o.kind == MethodKind::Getter && o.key.name == method.key.name);
        if method.kind == MethodKind::Setter {
            self.check_setter_returns(&method.function, method.key.span());
        }
        if method.kind == MethodKind::Setter && !body.iter().any(getter) {
            let name = format!("#{}", method.key.name);
            self.check_setter_type(method.function.params.first().map(|p| &p.pat), &name, method.key.span);
        }
    }

    /// A constructor or a method without a body that no later member of its name implements (TS2390, TS2391), a getter
    /// without a type and a setter without one and no getter (TS7033, TS7032, as `noImplicitAny` asks).
    fn check_method_shape(&mut self, member: &ClassMember, later: &[ClassMember], all: &[ClassMember]) {
        self.check_bodiless_method(member, later);
        if let ClassMember::Constructor(constructor) = member
            && constructor.body.is_none()
            && !self.ambient
            && !later.iter().any(|m| matches!(m, ClassMember::Constructor(c) if c.body.is_some()))
        {
            self.report_official(2390, constructor.span, "Constructor implementation is missing.".to_owned());
        }
        let ClassMember::Method(method) = member else { return };
        let name = prop_name(&method.key);
        // A getter without a body has no return to infer its property's type from (TS7033).
        if method.kind == MethodKind::Getter
            && method.function.body.is_none()
            && method.function.return_type.is_none()
            && let Some(shown) = name.clone().or_else(|| self.key_text(&method.key))
        {
            let message = format!(
                "Property '{shown}' implicitly has type 'any', because its get accessor lacks a return type annotation."
            );
            self.report_numbered(codes::IMPLICIT_ANY, 7033, method.key.span(), message);
        }
        if method.kind == MethodKind::Setter
            && !has_getter(method, all)
            && let Some(name) = name.or_else(|| self.key_text(&method.key))
        {
            self.check_setter_type(method.function.params.first().map(|p| &p.pat), &name, method.key.span());
        }
    }

    /// TS7032 at `at`, the name of a setter without a getter, when its parameter has no type to give the property.
    pub(crate) fn check_setter_type(&mut self, param: Option<&rtc_swc::ast::Pat>, name: &str, at: Span) {
        if param.is_none_or(annotated_param) {
            return;
        }
        let message = format!(
            "Property '{name}' implicitly has type 'any', because its set accessor lacks a parameter type annotation."
        );
        self.report_numbered(codes::IMPLICIT_ANY, 7032, at, message);
    }

    /// TS2612: a field of a derived class without an initializer that the base already has, not as an abstract
    /// member; as a class field it would set the base's property to `undefined`.
    fn check_field_overwrite(&mut self, id: u32, prop: &rtc_swc::ast::ClassProp, body: &[ClassMember]) {
        if prop.value.is_some() || prop.declare || prop.is_static || self.ambient {
            return;
        }
        let Some(base) = self.classes[id as usize].base else { return };
        let Some(name) = prop_name(&prop.key) else { return };
        // Its constructor gives it a value.
        if !prop.definite && self.assigned_in_constructor(body).is_none_or(|assigned| assigned.contains(&name)) {
            return;
        }
        let base_info = &self.classes[base as usize];
        // Implementing an abstract member of the base overwrites nothing.
        if !base_info.abstract_members.contains(&name) && self.is_class_field(base, &name) {
            let message = format!(
                "Property '{name}' will overwrite the base property in '{}'. If this is intentional, add an initializer. Otherwise, add a 'declare' modifier or remove the redundant declaration.",
                base_info.name
            );
            self.report_official(2612, prop.key.span(), message);
        }
    }

    /// The name of a member as messages write it: its key, or a computed key's source text between brackets.
    pub(crate) fn key_text(&self, key: &rtc_swc::ast::PropName) -> Option<String> {
        let rtc_swc::ast::PropName::Computed(computed) = key else { return prop_name(key) };
        let span = computed.expr.span();
        let (lo, hi) = (crate::binder::offset(span.lo) as usize, crate::binder::offset(span.hi) as usize);
        self.modules.get(self.file).and_then(|m| m.text.get(lo..hi)).map(|text| format!("[{text}]"))
    }

    /// A public field: `override`, and its initializer against its type, with `this` its class's instance (or the
    /// class, for a static field).
    fn check_field(&mut self, id: u32, prop: &rtc_swc::ast::ClassProp, body: &[ClassMember]) {
        let info = self.classes[id as usize].clone();
        if prop.type_ann.is_none()
            && prop.value.is_none()
            && self.inferred_field(prop.key.span()).is_none()
            && let Some(name) = self.key_text(&prop.key)
        {
            let message = format!("Member '{name}' implicitly has an 'any' type.");
            self.report_numbered(codes::IMPLICIT_ANY, 7008, prop.key.span(), message);
        }
        let marks = Marks {
            is_override: prop.is_override,
            is_static: prop.is_static,
            kind: MemberKind::of(prop.is_abstract, self.ambient || prop.declare),
        };
        self.check_override(id, &prop.key, marks);
        self.check_field_overwrite(id, prop, body);
        if prop.definite && prop.type_ann.is_none() && prop.value.is_none() {
            let message = "Declarations with definite assignment assertions must also have type annotations.";
            let at = Span { lo: prop.key.span().hi, hi: prop.key.span().hi + rtc_swc::common::BytePos(1) };
            self.report_official(1264, at, message.to_owned());
        }
        if !prop.is_static
            && let Some(name) = self.class_key_name(&prop.key)
        {
            self.check_accessor_override(id, &name, prop.key.span());
        }
        let Some(value) = &prop.value else {
            // What its annotation says is read again now that the class has all its members.
            if let Some(annotation) = &prop.type_ann {
                self.resolve(&annotation.type_ann);
            }
            return;
        };
        self.uninitialized_fields = if prop.is_static {
            statics_not_yet_initialized(prop.span.lo, body)
        } else {
            fields_not_yet_initialized(prop.key.span(), body)
        };
        self.push_this(ThisContext::Typed(if prop.is_static { info.value } else { info.instance }));
        self.in_field(prop.is_static, |c| match prop.type_ann.as_deref() {
            Some(annotation) => c.check_annotated_value(annotation, value, prop.key.span()),
            None => c.check_untyped_value(id, prop, value),
        });
        self.pop_this();
        self.uninitialized_fields.clear();
    }

    /// Checks the value of a field with `check`: that of an instance field runs when the class is instantiated.
    fn in_field(&mut self, is_static: bool, check: impl FnOnce(&mut Self)) {
        if !is_static {
            self.declared.field_scopes.push(self.scopes.len() + 1);
        }
        let around = if is_static { None } else { Some(std::mem::take(&mut self.declared.members.fields_around)) };
        self.declared.members.field_frames.push((self.scopes.len(), self.narrowing.len()));
        if is_static {
            check(self);
        } else {
            self.while_building(check);
        }
        self.declared.members.field_frames.pop();
        if let Some(around) = around {
            self.declared.field_scopes.pop();
            self.declared.members.fields_around = around;
        }
    }

    /// Enters a class written in the value of a field: the fields of the class around it that have no value yet, which it
    /// gives back for [`Self::leave_field_class`].
    fn enter_field_class(&mut self) -> Vec<String> {
        let waiting = std::mem::take(&mut self.uninitialized_fields);
        let around = self.class_stack.last().map(|id| self.classes[*id as usize].name.clone()).unwrap_or_default();
        self.declared.members.fields_around.push((around, waiting.clone()));
        waiting
    }

    fn leave_field_class(&mut self, waiting: Vec<String>) {
        self.declared.members.fields_around.pop();
        self.uninitialized_fields = waiting;
    }

    /// Whether `object.name` is a static field without a value yet of a class around the one being checked.
    fn waits_around(&self, object: &Expr, name: &str) -> bool {
        let Expr::Ident(class) = object else { return false };
        let waiting = &self.declared.members.fields_around;
        waiting.iter().any(|(around, fields)| **around == *class.sym && fields.iter().any(|field| field == name))
    }

    /// The value of a field against its annotation; the errors name the field at `name`.
    fn check_annotated_value(&mut self, annotation: &rtc_swc::ast::TsTypeAnn, value: &Expr, name: Span) {
        let declared = self.resolve(&annotation.type_ann);
        self.check_against(value, declared, name, false);
    }

    /// Two fields of one name on one side of a class (TS2300 at each), and a getter that returns no value (TS2378).
    fn check_duplicate_members(&mut self, body: &[ClassMember]) {
        self.check_method_overloads_fit(body);
        self.check_duplicate_methods(body);
        self.check_duplicate_private(body);
        self.check_member_kind_conflicts(body);
        let mut seen: Vec<(String, bool, Span)> = Vec::new();
        for member in body {
            let (key, is_static) = match member {
                ClassMember::ClassProp(prop) => (&prop.key, prop.is_static),
                ClassMember::Method(method) if method.kind == MethodKind::Getter => {
                    if let Some(body) = &method.function.body
                        && !body.stmts.iter().any(returns_value)
                    {
                        let message = "A 'get' accessor must return a value.".to_owned();
                        self.report_official(2378, method.key.span(), message);
                    }
                    continue;
                }
                _ => continue,
            };
            let Some(name) = prop_name(key) else { continue };
            if let Some((_, _, first)) = seen.iter().find(|(n, s, _)| *n == name && *s == is_static) {
                let first = *first;
                let message = format!("Duplicate identifier '{name}'.");
                if !self
                    .diagnostics
                    .iter()
                    .any(|d| d.start == crate::binder::offset(first.lo) && d.code == codes::DUPLICATE)
                {
                    self.report(codes::DUPLICATE, first, message.clone());
                }
                self.report(codes::DUPLICATE, key.span(), message);
            } else {
                seen.push((name, is_static, key.span()));
            }
        }
    }

    /// Two private members of one name: a static and an instance one are TS2804, two methods TS2393, a getter and
    /// a setter one accessor, and any other pair TS2300, each at both names.
    fn check_duplicate_private(&mut self, body: &[ClassMember]) {
        let is_overload =
            |span: Span| body.iter().filter_map(WrittenMethod::of).any(|m| m.at == span && m.is_overload());
        let members: Vec<(String, bool, Option<MethodKind>, Span)> = body
            .iter()
            .filter_map(|member| match member {
                ClassMember::PrivateProp(p) => Some((p.key.name.to_string(), p.is_static, None, p.key.span)),
                ClassMember::PrivateMethod(m) => Some((m.key.name.to_string(), m.is_static, Some(m.kind), m.key.span)),
                _ => None,
            })
            .collect();
        for (i, (name, is_static, kind, span)) in members.iter().enumerate() {
            for (other_static, other_kind, other_span) in
                members[i + 1..].iter().filter(|(n, ..)| n == name).map(|(_, s, k, at)| (s, k, at))
            {
                let accessors = matches!(
                    (kind, other_kind),
                    (Some(MethodKind::Getter), Some(MethodKind::Setter))
                        | (Some(MethodKind::Setter), Some(MethodKind::Getter))
                );
                let (official, message) = if is_static != other_static {
                    let text = "Static and non static members cannot share the same private name.";
                    (2804, format!("Duplicate identifier '#{name}'. {text}"))
                } else if *kind == Some(MethodKind::Method) && *other_kind == Some(MethodKind::Method) {
                    if is_overload(*span) || is_overload(*other_span) {
                        continue;
                    }
                    (2393, "Duplicate function implementation.".to_owned())
                } else if accessors {
                    continue;
                } else {
                    (2300, format!("Duplicate identifier '#{name}'."))
                };
                self.report_official(official, *span, message.clone());
                self.report_official(official, *other_span, message);
            }
        }
    }

    /// TS2300 at both members of one name on one side of a class when they are of kinds that cannot share it: a
    /// method and an accessor, two getters, two setters, or a field and a method or an accessor.
    fn check_member_kind_conflicts(&mut self, body: &[ClassMember]) {
        // (name, static, kind: 0 field, 1 method with a body, 2 getter, 3 setter, where)
        let mut members: Vec<(String, bool, u8, Span)> = Vec::new();
        for member in body {
            let entry = match member {
                ClassMember::ClassProp(p) => self.class_key_name(&p.key).map(|n| (n, p.is_static, 0, p.key.span())),
                ClassMember::Method(m) if m.kind != MethodKind::Method || m.function.body.is_some() => {
                    let kind = match m.kind {
                        MethodKind::Method => 1,
                        MethodKind::Getter => 2,
                        MethodKind::Setter => 3,
                    };
                    self.class_key_name(&m.key).map(|n| (n, m.is_static, kind, m.key.span()))
                }
                _ => None,
            };
            members.extend(entry);
        }
        // Two fields and two methods have their own errors; a getter and a setter are one accessor.
        let allowed = |one: u8, other: u8| matches!((one, other), (0, 0) | (1, 1) | (2, 3) | (3, 2));
        // The members that make one symbol: one that cannot join it is an error at each of them.
        let mut joined: Vec<(String, bool, u8, Span)> = Vec::new();
        for (name, is_static, kind, span) in members {
            let same: Vec<(u8, Span)> =
                joined.iter().filter(|(n, s, ..)| *n == name && *s == is_static).map(|m| (m.2, m.3)).collect();
            if same.iter().all(|(other, _)| allowed(*other, kind)) {
                joined.push((name, is_static, kind, span));
                continue;
            }
            for at in same.iter().map(|(_, at)| *at).chain([span]) {
                self.report_official(2300, at, format!("Duplicate identifier '{name}'."));
            }
        }
    }

    /// TS2393 at each method with a body whose name another method with a body has on the same side of the class.
    fn check_duplicate_methods(&mut self, body: &[ClassMember]) {
        let methods: Vec<(String, bool, Span)> = body
            .iter()
            .filter_map(|member| match member {
                ClassMember::Method(m) if m.kind == MethodKind::Method && m.function.body.is_some() => {
                    prop_name(&m.key).map(|name| (name, m.is_static, m.key.span()))
                }
                _ => None,
            })
            .collect();
        for (name, is_static, span) in &methods {
            if methods.iter().filter(|(n, s, _)| n == name && s == is_static).count() > 1 {
                self.report_official(2393, *span, "Duplicate function implementation.".to_owned());
            }
        }
    }

    /// TS2729: `this.#name` read or written in a field initializer, for a `#name` field not initialized yet.
    pub(crate) fn check_private_field_order(&mut self, member: &MemberExpr, name: &rtc_swc::ast::PrivateName) {
        let key = format!("#{}", name.name);
        if matches!(member.obj.as_ref(), Expr::This(_)) && self.uninitialized_fields.contains(&key) {
            let message = format!("Property '{key}' is used before its initialization.");
            self.report_official(2729, name.span, message);
        }
    }

    /// TS2729: `this.name` read or written in a field initializer, for a field not initialized yet.
    pub(crate) fn check_field_order(&mut self, member: &MemberExpr, name: &rtc_swc::ast::IdentName) {
        self.check_later_static(member, name);
        // `this.x`, or `C.x` for a static of the class `C` being initialized.
        let class_name = self.class_stack.last().map(|id| self.classes[*id as usize].name.clone());
        let read = match member.obj.as_ref() {
            Expr::This(_) => true,
            Expr::Ident(ident) => class_name.is_some_and(|n| *n == *ident.sym),
            _ => false,
        };
        let waits = read && self.uninitialized_fields.iter().any(|f| *f == *name.sym);
        if waits || self.waits_around(&member.obj, &name.sym) {
            let message = format!("Property '{}' is used before its initialization.", name.sym);
            self.report_official(2729, name.span, message);
        }
    }

    /// TS2729 for a static field of a class declared later, read while a field is given its value.
    fn check_later_static(&mut self, member: &MemberExpr, name: &rtc_swc::ast::IdentName) {
        let Expr::Ident(ident) = member.obj.as_ref() else { return };
        if self.declared.members.field_frames.is_empty() || !self.is_early_read(&ident.sym) {
            return;
        }
        let Some(symbol) = self.lookup(&ident.sym) else { return };
        let Type::Class(id) = *self.types.get(self.symbols[symbol].ty) else { return };
        let is_method =
            |ty: TypeId| matches!(self.types.get(ty), Type::Object { calls, .. } if calls.iter().any(|c| c.method));
        if self.classes[id as usize].statics.iter().any(|p| *p.name == *name.sym && !is_method(p.ty)) {
            let message = format!("Property '{}' is used before its initialization.", name.sym);
            self.report_official(2729, name.span, message);
        }
    }

    fn check_method(
        &mut self,
        function: &rtc_swc::ast::Function,
        this: TypeId,
        contextual: Option<&crate::intern::Signature>,
        kind: MethodKind,
    ) -> TypeId {
        // The type written after a setter (TS1095) asks nothing of its body.
        let returned = function.return_type.as_deref().filter(|_| kind != MethodKind::Setter);
        self.push_this(ThisContext::Typed(this));
        let body = function.body.as_ref().map(|b| b.stmts.as_slice());
        let ty = self.with_type_params(function.type_params.as_deref(), |c| {
            c.function_kind = crate::lib_types::FunctionKind {
                is_async: function.is_async,
                is_generator: function.is_generator,
                is_expression: false,
            };
            c.declared.members.of_value = c.declared.members.in_class_value;
            // A `this` parameter says what `this` is in the body.
            let own = c.declared_this(function);
            if let Some(own) = own {
                c.push_this(ThisContext::Typed(own));
            }
            let ty = c.check_function(&function.params, body, returned, contextual);
            if own.is_some() {
                c.pop_this();
            }
            c.record_generator(function, ty);
            if body.is_some() && function.return_type.is_none() {
                c.record_inferred_return(function, ty);
            }
            ty
        });
        self.pop_this();
        ty
    }

    /// Keeps what a method without a return type returns, for the class's type once its body is checked.
    fn record_inferred_return(&mut self, function: &rtc_swc::ast::Function, ty: TypeId) {
        let Type::Object { calls, .. } = self.types.get(ty) else { return };
        let Some(ret) = calls.first().map(|call| call.ret).filter(|ret| *ret != well_known::ERROR) else { return };
        let place = (self.file, function.span);
        if calls.first().is_some_and(|call| call.is_fresh) {
            self.declared.fresh.results.insert(place);
        }
        self.declared
            .inferred_predicates
            .extend(calls.first().and_then(|call| call.predicate).map(|told| (place, told)));
        let ret = match self.this_types.last().copied() {
            Some(ThisContext::Typed(this)) if matches!(self.types.get(this), Type::Object { .. }) => {
                self.returned_instance(ret, this)
            }
            _ => ret,
        };
        self.declared.inferred_returns.insert(place, ret);
    }

    /// Whether a member of `class` was found to have a type its declaration does not say: a field's, or what a method
    /// returns.
    pub(crate) fn has_inferred_members(&self, class: &Class) -> bool {
        self.has_inferred_fields(class)
            || class.body.iter().any(|member| {
                let function = match member {
                    ClassMember::Method(method) => &method.function,
                    ClassMember::PrivateMethod(method) => &method.function,
                    _ => return false,
                };
                self.declared.inferred_returns.contains_key(&(self.file, function.span))
            })
    }

    /// `override` on a member the base has not on the same side (TS4113), or a member that overrides one without it
    /// (TS4114, and TS4116 for an abstract member that overrides an abstract one, as `noImplicitOverride` asks), which an
    /// ambient member need not say.
    fn check_override(&mut self, id: u32, key: &rtc_swc::ast::PropName, marks: Marks) {
        let Marks { is_override, is_static, kind } = marks;
        let asked = !is_override && kind != MemberKind::Ambient;
        let at = key.span();
        let Some(name) = self.class_key_name(key) else {
            if is_override && matches!(key, rtc_swc::ast::PropName::Computed(_)) {
                let message = "This member cannot have an 'override' modifier because its name is dynamic.".to_owned();
                self.report_official(4127, at, message);
            }
            return;
        };
        let Some(base) = self.classes[id as usize].base else {
            if is_override {
                let class = self.classes[id as usize].name.clone();
                let message = format!(
                    "This member cannot have an 'override' modifier because its containing class '{class}' does not extend another class."
                );
                self.report_numbered(codes::OVERRIDE, 4112, at, message);
            }
            return;
        };
        let base_info = self.classes[base as usize].clone();
        let inherited = if is_static {
            base_info.statics.iter().any(|p| p.name == name)
        } else {
            self.own_property(base_info.instance, &name).is_some()
        };
        // Implementing an abstract member needs no `override`; declaring it abstract again does.
        let over_abstract = !is_static && base_info.abstract_members.contains(&name);
        if inherited && asked && over_abstract && kind == MemberKind::Abstract {
            let message = format!(
                "This member must have an 'override' modifier because it overrides an abstract method that is declared in the base class '{}'.",
                base_info.name
            );
            self.report_numbered(codes::OVERRIDE, 4116, at, message);
        } else if inherited && asked && !over_abstract {
            let message = format!(
                "This member must have an 'override' modifier because it overrides a member in the base class '{}'.",
                base_info.name
            );
            self.report(codes::OVERRIDE, at, message);
        } else if !inherited && is_override {
            self.report_no_override((&name, at), &base_info, is_static);
        }
    }

    /// TS4113 for a member `name` marked `override` that `base` does not have; TS4117 when a member of it is spelled
    /// much the same.
    fn report_no_override(&mut self, (name, at): (&str, Span), base: &crate::classes::ClassInfo, is_static: bool) {
        let members = if is_static { base.statics.clone() } else { self.types.declared_properties(base.instance) };
        let written = members.iter().map(|p| p.name.as_str()).filter(|name| !crate::intern::is_signature_key(name));
        let close = crate::binder::suggestion(name, written.filter(|name| *name != crate::inferred_members::CLASS));
        let message = format!(
            "This member cannot have an 'override' modifier because it is not declared in the base class '{}'.",
            base.name
        );
        match close {
            Some(close) => {
                let message = format!("{message} Did you mean '{close}'?");
                self.report_numbered(codes::OVERRIDE, 4117, at, message);
            }
            None => self.report_numbered(codes::OVERRIDE, 4113, at, message),
        }
    }

    fn check_constructor(&mut self, id: u32, constructor: &rtc_swc::ast::Constructor) {
        self.check_constructor_this_types(constructor);
        let info = self.classes[id as usize].clone();
        self.push_scope();
        let pats: Vec<rtc_swc::ast::Pat> = constructor
            .params
            .iter()
            .map(|param| match param {
                ParamOrTsParamProp::Param(param) => param.pat.clone(),
                ParamOrTsParamProp::TsParamProp(prop) => match &prop.param {
                    TsParamPropParam::Ident(binding) => rtc_swc::ast::Pat::Ident(binding.clone()),
                    TsParamPropParam::Assign(assign) => rtc_swc::ast::Pat::Assign(assign.clone()),
                },
            })
            .collect();
        let refs: Vec<&rtc_swc::ast::Pat> = pats.iter().collect();
        self.check_constructor_property_names(constructor);
        // The parameters' defaults run in the constructor: `this` there is the instance, still unready in a
        // derived class before `super()` (TS17009).
        let derived = info.base.is_some();
        let saved = std::mem::replace(&mut self.super_pending, derived);
        self.push_this(ThisContext::Typed(info.instance));
        self.record_parameter_properties(constructor);
        self.while_building(|c| c.bind_params(&refs, None));
        self.check_parameter_overrides(id, constructor);
        self.constructors.push(id);
        if let Some(body) = &constructor.body {
            let context = crate::binder::ReturnContext {
                scope: self.scopes.len(),
                start: body.span.lo,
                frames: self.narrowing.len(),
                instance: Some(info.instance),
                ..crate::binder::ReturnContext::default()
            };
            self.in_function(context, |c| c.check_body(&body.stmts));
            if derived && !body.stmts.iter().any(calls_super) {
                let message = "Constructors for derived classes must contain a 'super' call.".to_owned();
                self.report_official(2377, constructor.span, message);
            }
        }
        self.constructors.pop();
        self.pop_this();
        self.super_pending = saved;
        self.pop_scope();
    }

    /// Where each parameter property of a constructor starts, by its name: an untyped one is TS7006 at its modifier.
    fn record_parameter_properties(&mut self, constructor: &rtc_swc::ast::Constructor) {
        for param in &constructor.params {
            if let ParamOrTsParamProp::TsParamProp(prop) = param
                && let TsParamPropParam::Ident(binding) = &prop.param
            {
                self.declared.parameter_properties.insert((self.file, binding.id.span.lo), prop.span);
            }
        }
    }

    /// TS4115: a parameter property that overrides a member of the base class without `override`.
    /// TS2610 for a field over an accessor of the base, which an assignment in the base would not reach.
    fn check_accessor_override(&mut self, id: u32, name: &str, at: Span) {
        let class = &self.classes[id as usize];
        let Some(base) = class.base.map(|base| &self.classes[base as usize]) else { return };
        let Some(inherited) = self.own_property(base.instance, name) else { return };
        let is_method =
            matches!(self.types.get(inherited), Type::Object { calls, .. } if calls.iter().any(|c| c.method));
        let is_accessor = base.prototype_members.iter().any(|member| member == name) && !is_method;
        if !is_accessor || base.abstract_members.iter().any(|member| member == name) {
            return;
        }
        let message = format!(
            "'{name}' is defined as an accessor in class '{}', but is overridden here in '{}' as an instance property.",
            base.name, class.name
        );
        self.report_official(2610, at, message);
    }

    /// Whether the member `name` that class `id` inherits comes from a class of the library.
    fn is_of_library(&self, id: u32, name: &str) -> bool {
        let bases = std::iter::successors(self.classes[id as usize].base, |base| self.classes[*base as usize].base);
        let having = bases
            .take(self.classes.len())
            .filter(|base| self.own_property(self.classes[*base as usize].instance, name).is_some());
        having.last().is_some_and(|first| {
            let file = self.classes[first as usize].file;
            self.comes_with_rt(file) || self.declared.errors == Some(file)
        })
    }

    /// A method over a member of the base that is none (TS2425, TS2426), and an accessor over a method (TS2423) or a field
    /// (TS2611) of it.
    fn check_member_kind(&mut self, id: u32, method: &rtc_swc::ast::ClassMethod, body: &[ClassMember]) {
        let Some(name) = self.class_key_name(&method.key).filter(|_| !method.is_static) else { return };
        // Both accessors of a pair are one member, at its first.
        let first = body.iter().find_map(|member| match member {
            ClassMember::Method(m) if !m.is_static && prop_name(&m.key).as_ref() == Some(&name) => Some(m.span),
            _ => None,
        });
        let Some(base) = self.classes[id as usize].base.map(|base| self.classes[base as usize].clone()) else { return };
        let inherited = self.own_property(base.instance, &name).filter(|ty| *ty != well_known::ERROR);
        let Some(inherited) = inherited.filter(|_| first.is_none_or(|first| first == method.span)) else { return };
        let over_method =
            matches!(self.types.get(inherited), Type::Object { calls, .. } if calls.iter().any(|c| c.method));
        let over_accessor = !over_method && base.prototype_members.contains(&name);
        let (class, of) = (self.classes[id as usize].name.clone(), base.name);
        let other = |was: &str, is: &str| {
            format!(
                "Class '{of}' defines instance member {was}, but extended class '{class}' defines it as instance member {is}."
            )
        };
        let (official, message) = match (method.kind == MethodKind::Method, over_method, over_accessor) {
            (true, true, _) | (false, false, true) => return,
            (true, false, true) => (2426, other(&format!("accessor '{name}'"), "function")),
            (true, false, false) => (2425, other(&format!("property '{name}'"), "function")),
            (false, true, _) => (2423, other(&format!("function '{name}'"), "accessor")),
            // What the library declares says only that the property is there.
            (false, false, false) if base.abstract_members.contains(&name) || self.is_of_library(id, &name) => return,
            (false, false, false) => (
                2611,
                format!(
                    "'{name}' is defined as a property in class '{of}', but is overridden here in '{class}' as an accessor."
                ),
            ),
        };
        self.report_official(official, method.key.span(), message);
    }

    fn check_parameter_overrides(&mut self, id: u32, constructor: &rtc_swc::ast::Constructor) {
        let Some(base) = self.classes[id as usize].base else { return };
        let base_info = self.classes[base as usize].clone();
        for param in &constructor.params {
            let (ParamOrTsParamProp::TsParamProp(prop), Some(ident)) =
                (param, crate::classes::parameter_property(param))
            else {
                continue;
            };
            self.check_accessor_override(id, &ident.sym, ident.span);
            if prop.is_override {
                continue;
            }
            let inherited = matches!(self.types.get(base_info.instance), Type::Object { properties, .. } if properties.iter().any(|p| *p.name == *ident.sym));
            if inherited {
                let message = format!(
                    "This parameter property must have an 'override' modifier because it overrides a member in base class '{}'.",
                    base_info.name
                );
                self.report_numbered(codes::OVERRIDE, 4115, prop.span, message);
            }
        }
    }

    /// Fields with a type that holds no `undefined`, no initializer and no assignment on some way through the
    /// constructor (TS2564, as `strictPropertyInitialization` asks). Those of an ambient class have it elsewhere.
    fn check_initialized(&mut self, class: &Class) {
        if self.ambient {
            return;
        }
        let Some(assigned) = self.assigned_in_constructor(&class.body) else { return };
        for member in &crate::field_types::with_accessors_as_fields(&class.body) {
            // A field that needs a value: neither given one, nor optional, static, abstract, declared or definite.
            let (name, annotation, at) = match member {
                ClassMember::ClassProp(prop) => {
                    if !needs_value(prop) {
                        continue;
                    }
                    // A computed name is written as its expression, between brackets.
                    let name = prop_name(&prop.key).or_else(|| self.key_text(&prop.key)).unwrap_or_default();
                    (name, &prop.type_ann, prop.key.span())
                }
                ClassMember::PrivateProp(prop) => {
                    let skipped = prop.value.is_some() || prop.is_optional || prop.is_static || prop.definite;
                    if skipped {
                        continue;
                    }
                    (format!("#{}", prop.key.name), &prop.type_ann, prop.key.span)
                }
                _ => continue,
            };
            let Some(annotation) = annotation else { continue };
            if assigned.contains(&name) {
                continue;
            }
            let ty = self.resolve(&annotation.type_ann);
            // A type parameter of the class may be any type, `undefined` excluded: it needs an initializer too.
            let parameter = matches!(annotation.type_ann.as_ref(), rtc_swc::ast::TsType::TsTypeRef(r)
                if matches!(&r.type_name, rtc_swc::ast::TsEntityName::Ident(n)
                    if class.type_params.as_ref().is_some_and(|p| p.params.iter().any(|tp| tp.name.sym == n.sym))));
            let open = !parameter && ty == well_known::ERROR && !self.is_waiting_mapped(&annotation.type_ann)
                || ty == well_known::UNKNOWN
                || self.types.members(ty).contains(&well_known::UNDEFINED);
            if !open {
                let message =
                    format!("Property '{name}' has no initializer and is not definitely assigned in the constructor.");
                self.report(codes::UNINITIALIZED, at, message);
            }
        }
    }

    /// The index of a class expression or an `export default` class, built on first use.
    pub(crate) fn class_expr_id(&mut self, class: &rtc_swc::ast::ClassExpr) -> u32 {
        let (span, name) = match &class.ident {
            Some(ident) => (ident.span, ident.sym.to_string()),
            None => (class.class.span, "(Anonymous class)".to_owned()),
        };
        let known = self.class_ids.contains_key(&(self.file, span));
        let id = self.class_id(span, &name);
        if !known || self.classes[id as usize].instance == well_known::ERROR {
            self.with_type_params(class.class.type_params.as_deref(), |c| c.build_class(id, &class.class));
        }
        id
    }

    /// A class expression: its body checked, its value the class.
    pub(crate) fn class_expr(&mut self, class: &rtc_swc::ast::ClassExpr, expected: Option<TypeId>) -> TypeId {
        let outer = std::mem::replace(&mut self.declared.class_context, expected);
        let value = self.class_expr_in(class);
        self.declared.class_context = outer;
        value
    }

    fn class_expr_in(&mut self, class: &rtc_swc::ast::ClassExpr) -> TypeId {
        let Some(name) = &class.ident else {
            let id = self.class_expr_id(class);
            self.record_late_class(id, &class.class);
            let value = self.classes[id as usize].value;
            self.check_class_value(id, &class.class, class.class.span);
            if self.has_inferred_members(&class.class) {
                self.with_type_params(class.class.type_params.as_deref(), |c| c.build_class(id, &class.class));
            }
            return value;
        };
        // Its name is bound inside it, as a value and as a type.
        self.push_scope();
        self.declare_type(&name.sym, well_known::ERROR);
        let params = self.type_param_list(class.class.type_params.as_deref());
        let generic = self.generic_id(name.span, &name.sym, params.clone());
        self.declare_generic(&name.sym, params, generic);
        let id = self.class_expr_id(class);
        let value = self.classes[id as usize].value;
        self.declare_type(&name.sym, self.classes[id as usize].instance);
        let symbol = self.declare(&name.sym, value, crate::binder::SymbolKind::Class, name.span);
        self.symbols[symbol].reached = true;
        self.mark_assigned(symbol);
        // The members that name the class read it now that its name is bound.
        let instance = self.with_type_params(class.class.type_params.as_deref(), |c| c.build_class(id, &class.class));
        self.set_generic_body(generic, instance);
        self.declare_type(&name.sym, instance);
        self.record_late_class(id, &class.class);
        self.check_class_value(id, &class.class, name.span);
        if self.has_inferred_members(&class.class) {
            self.with_type_params(class.class.type_params.as_deref(), |c| c.build_class(id, &class.class));
        }
        self.pop_scope();
        value
    }

    /// `new C(…)`: the instance of a class (TS2511 for an abstract one), its arguments checked against the
    /// constructor's parameters.
    pub(crate) fn new_instance(&mut self, new: &rtc_swc::ast::NewExpr, expected: Option<TypeId>) -> TypeId {
        self.check_type_arguments(new.type_args.as_deref());
        let callee = self.check_expr(&new.callee, None);
        let callee = self.defined(&new.callee, callee);
        let args = new.args.as_deref().unwrap_or_default();
        let Type::Class(id) = *self.types.get(callee) else {
            // A value with construct signatures (`new (s: string) => T`) is called through them.
            if let Some(construct) = self.construct_signatures(callee).or_else(|| self.union_construct(callee)) {
                if self.makes_abstract(callee) {
                    let message = "Cannot create an instance of an abstract class.".to_owned();
                    self.report(codes::ABSTRACT, new.span, message);
                }
                let given = new.type_args.iter().flat_map(|a| &a.params).map(|t| self.resolve(t)).collect();
                self.give_type_arguments(given, new.type_args.as_deref());
                self.call_expected = expected;
                let ty = self.construct_call(new, construct);
                self.record_instantiated_callee(&new.callee, new.span);
                self.give_type_arguments(Vec::new(), None);
                return ty;
            }
            self.check_untold_arguments(&new.callee, args);
            self.check_not_constructable(new, callee);
            return well_known::ERROR;
        };
        let info = self.classes[id as usize].clone();
        if info.is_abstract {
            self.report(codes::ABSTRACT, new.span, "Cannot create an instance of an abstract class.".to_owned());
        }
        self.check_constructor_access(id, new.span);
        let given: Vec<TypeId> = new.type_args.iter().flat_map(|a| &a.params).map(|t| self.resolve(t)).collect();
        let instance = self.new_of_class(new, info, &given, expected);
        self.check_option_result(instance, new.span);
        instance
    }

    /// `new C(…)` of the class `info`, with the type arguments `given`.
    fn new_of_class(
        &mut self,
        new: &rtc_swc::ast::NewExpr,
        info: crate::classes::ClassInfo,
        given: &[TypeId],
        expected: Option<TypeId>,
    ) -> TypeId {
        let args = new.args.as_deref().unwrap_or_default();
        if info.construct.type_params.is_empty() && !info.overloads.is_empty() {
            return self.overloaded_new(new, info.overloads, given, expected);
        }
        if let Some(at) = crate::type_argument_counts::written_at(new.type_args.as_deref())
            && info.overloads.is_empty()
            && !self.type_argument_count_fits(&info.construct.type_params, given.len(), at)
        {
            return self.miscounted_call(&info.construct, given, args);
        }
        if info.construct.type_params.is_empty() {
            let signature =
                self.types.intern(Type::Object { properties: Vec::new(), calls: vec![info.construct.clone()] });
            self.call_type(new.span, &new.callee, signature, args);
            return info.instance;
        }
        // The span runs from the class's name to the end of its type arguments, where the rules point.
        let end = new.type_args.as_ref().map_or(new.callee.span().hi, |a| a.span.hi);
        let at = Span { lo: new.callee.span().lo, hi: end };
        if !info.overloads.is_empty() {
            self.last_type_arguments.clear();
            let instance = self.overloaded_new(new, info.overloads, given, expected);
            let arguments = std::mem::take(&mut self.last_type_arguments);
            self.record_instantiation(&new.callee, at, arguments, !given.is_empty());
            return instance;
        }
        // A generic class: its type arguments, given or inferred, make the instance.
        self.call_expected = expected;
        let construct = self.instantiate_at_call(&info.construct, given, args);
        let written: Vec<Span> = new.type_args.iter().flat_map(|a| &a.params).map(Spanned::span).collect();
        self.record_type_arguments_at(new.span, &written);
        let arguments = std::mem::take(&mut self.last_type_arguments);
        self.record_instantiation(&new.callee, at, arguments, !given.is_empty());
        let instance = construct.ret;
        let signature = self.types.intern(Type::Object { properties: Vec::new(), calls: vec![construct] });
        self.call_type(new.span, &new.callee, signature, args);
        instance
    }

    /// `new C(…)` through the construct signatures `calls` of its class, with the type arguments `given`.
    fn overloaded_new(
        &mut self,
        new: &rtc_swc::ast::NewExpr,
        calls: Vec<crate::intern::Signature>,
        given: &[TypeId],
        expected: Option<TypeId>,
    ) -> TypeId {
        let signature = self.types.intern(Type::Object { properties: Vec::new(), calls });
        self.give_type_arguments(given.to_vec(), new.type_args.as_deref());
        self.call_expected = expected;
        let ty = self.call_type(new.span, &new.callee, signature, new.args.as_deref().unwrap_or_default());
        self.give_type_arguments(Vec::new(), None);
        ty
    }

    /// The construct signatures of a value's type, as a function type of them; a type parameter's are its
    /// constraint's.
    pub(crate) fn construct_signatures(&mut self, ty: TypeId) -> Option<TypeId> {
        let ty = self.types.expand(ty);
        match self.types.get(ty).clone() {
            Type::Object { properties, .. } => {
                properties.iter().find(|p| crate::intern::is_construct_key(&p.name)).map(|p| p.ty)
            }
            Type::Param(param) => {
                let constraint = self.types.constraint(param)?;
                if constraint == ty { None } else { self.construct_signatures(constraint) }
            }
            _ => None,
        }
    }

    /// A private constructor is reached only inside its class (TS2673), a protected one inside its class and the
    /// classes derived from it (TS2674).
    fn check_constructor_access(&mut self, id: u32, at: Span) {
        let info = &self.classes[id as usize];
        let (official, kind) = match info.constructor_access {
            Some(rtc_swc::ast::Accessibility::Private) => (2673, "private"),
            Some(rtc_swc::ast::Accessibility::Protected) => (2674, "protected"),
            _ => return,
        };
        let derives = |mut class: Option<u32>, classes: &[crate::classes::ClassInfo]| {
            let mut depth = 0;
            while let Some(current) = class {
                if current == id || depth > classes.len() {
                    return current == id;
                }
                class = classes[current as usize].base;
                depth += 1;
            }
            false
        };
        let inside =
            self.class_stack.iter().any(|c| *c == id || (official == 2674 && derives(Some(*c), &self.classes)));
        if !inside {
            let message = format!(
                "Constructor of class '{}' is {kind} and only accessible within the class declaration.",
                info.name
            );
            self.report_official(official, at, message);
        }
    }

    /// `new` on a value that is not a class: a function, which has call signatures but no construct one, is
    /// TS7009 (its instance implicitly `any`); a primitive is TS2351.
    fn check_not_constructable(&mut self, new: &rtc_swc::ast::NewExpr, callee: TypeId) {
        let callee = self.known(&new.callee, callee);
        if callee == well_known::ERROR {
            return;
        }
        if self.is_primitive(callee) {
            let shown = self.types.display(callee);
            let message =
                format!("This expression is not constructable.\n  Type '{shown}' has no construct signatures.");
            self.report_official(2351, new.callee.span(), message);
            return;
        }
        let expanded = self.types.expand(callee);
        if matches!(self.types.get(expanded), Type::Object { calls, .. } if !calls.is_empty()) {
            let message = "'new' expression, whose target lacks a construct signature, implicitly has an 'any' type.";
            self.report_numbered(codes::IMPLICIT_ANY, 7009, new.span, message.to_owned());
        }
    }

    /// The class whose base `super` names here: the innermost one, or the one around it inside a computed name.
    fn super_class(&self) -> Option<u32> {
        let innermost = self.class_stack.last().copied();
        let skip = usize::from(innermost.is_some() && innermost == self.computed_name_of);
        self.class_stack.iter().rev().nth(skip).copied()
    }

    /// What the class whose `super` is read gives the type parameters of its base.
    fn base_arguments(&self) -> Vec<(u32, TypeId)> {
        self.super_class().map(|id| self.classes[id as usize].base_arguments.clone()).unwrap_or_default()
    }

    /// `super(…)` in a derived constructor: its arguments against the base constructor's parameters.
    pub(crate) fn super_call(&mut self, call: &rtc_swc::ast::CallExpr) -> TypeId {
        // A constructor's `super()` cannot be in a computed member name, which runs outside it.
        if self.declared.in_computed_name {
            let at = Span { lo: call.span.lo, hi: call.span.lo + rtc_swc::common::BytePos(5) };
            self.report_official(2466, at, "'super' cannot be referenced in a computed property name.".to_owned());
            for arg in &call.args {
                self.check_expr(&arg.expr, None);
            }
            return well_known::ERROR;
        }
        // A `super()` call belongs in a constructor, not in a nested function nor a field (TS2337).
        let in_constructor = self.returns.iter().any(|r| r.instance.is_some());
        if !in_constructor {
            let at = Span { lo: call.span.lo, hi: call.span.lo + rtc_swc::common::BytePos(5) };
            let message =
                "Super calls are not permitted outside constructors or in nested functions inside constructors.";
            self.report_official(2337, at, message.to_owned());
            for arg in &call.args {
                self.check_expr(&arg.expr, None);
            }
            return well_known::VOID;
        }
        let base = self.super_class().and_then(|id| self.classes[id as usize].base);
        // A base with other type arguments than it takes has no constructor to check the arguments with.
        if self.super_class().is_some_and(|id| self.declared.unfit_bases.contains(&id)) {
            self.check_args_alone(&call.args);
            self.super_pending = false;
            return well_known::VOID;
        }
        let overloads =
            self.super_class().map(|id| self.classes[id as usize].base_overloads.clone()).unwrap_or_default();
        let Some(base) = base else {
            for arg in &call.args {
                self.check_expr(&arg.expr, None);
            }
            self.super_pending = false;
            self.report_super_call_without_base(call.span);
            return well_known::VOID;
        };
        let inherited =
            crate::intern::Signature { type_params: Vec::new(), ..self.classes[base as usize].construct.clone() };
        let arguments = self.base_arguments();
        let construct = self.types.substitute_signature(&inherited, &arguments);
        let calls = if overloads.is_empty() { vec![construct] } else { overloads };
        let signature = self.types.intern(Type::Object { properties: Vec::new(), calls });
        let callee = Expr::Invalid(rtc_swc::ast::Invalid { span: call.span });
        self.call_type(call.span, &callee, signature, &call.args);
        // The arguments run before the base constructor: `this` among them is still an error.
        self.super_pending = false;
        well_known::VOID
    }

    /// `super()` in a class with no base class to call: one that extends nothing is TS2335, one that extends `null`
    /// TS17005.
    fn report_super_call_without_base(&mut self, span: Span) {
        let Some(class) = self.super_class().map(|id| self.classes[id as usize].clone()) else { return };
        let at = Span { lo: span.lo, hi: span.lo + rtc_swc::common::BytePos(5) };
        if class.extends_null {
            let message = "A constructor cannot contain a 'super' call when its class extends 'null'.";
            self.report_official(17005, at, message.to_owned());
        } else if !class.derived {
            self.report_official(2335, at, "'super' can only be referenced in a derived class.".to_owned());
        }
    }

    /// `this`: TS17009 before `super()` in a derived constructor.
    pub(crate) fn this_value(&mut self, span: Span) -> TypeId {
        // A computed member name is evaluated outside the class's instances and statics.
        if self.declared.in_computed_name {
            self.report_official(2465, span, "'this' cannot be referenced in a computed property name.".to_owned());
            // It has the type of the objects all the same, which says what members are read from it.
            let class = self.computed_name_of.map(|id| self.classes[id as usize].instance);
            return class.unwrap_or(well_known::ERROR);
        }
        if self.super_pending {
            let message = "'super' must be called before accessing 'this' in the constructor of a derived class.";
            self.report_official(17009, span, message.to_owned());
        }
        // `this` in a plain function is `strict::free-this`, the official TS2683, reported by the strict rules.
        match self.this_types.last() {
            // A test of `this` leaves it narrower, as it does with a name.
            Some(ThisContext::Typed(ty)) => match self.declared.this_symbols.last() {
                Some(Some(symbol)) => self.type_here(*symbol),
                _ => self.own_this(*ty),
            },
            Some(ThisContext::Implicit) | None => well_known::ERROR,
        }
    }

    /// The `this` type when `ty` is the type of the objects of the class being checked; otherwise `ty`.
    pub(crate) fn own_this(&self, ty: TypeId) -> TypeId {
        let own = self.class_stack.last().is_some_and(|id| self.classes[*id as usize].instance == ty);
        self.declared.this_type.filter(|_| own).unwrap_or(ty)
    }

    /// `super.name`: a member of the base class's instance.
    pub(crate) fn super_member(&mut self, prop: &rtc_swc::ast::SuperPropExpr) -> TypeId {
        // A derived constructor reads its base's members only once `super()` has run (TS17011).
        if self.super_pending {
            let at = Span { lo: prop.span.lo, hi: prop.span.lo + rtc_swc::common::BytePos(5) };
            let message =
                "'super' must be called before accessing a property of 'super' in the constructor of a derived class.";
            self.report_official(17011, at, message.to_owned());
        }
        // A computed name is evaluated outside its class: `super` there is the enclosing class's, and with none it
        // is TS2466.
        if self.declared.in_computed_name && self.super_class().is_none() {
            let at = Span { lo: prop.span.lo, hi: prop.span.lo + rtc_swc::common::BytePos(5) };
            self.report_official(2466, at, "'super' cannot be referenced in a computed property name.".to_owned());
            return well_known::ERROR;
        }
        // A plain function has a `this` of its own and no `super` (TS2660).
        if matches!(self.this_types.last(), Some(ThisContext::Implicit)) {
            let at = Span { lo: prop.span.lo, hi: prop.span.lo + rtc_swc::common::BytePos(5) };
            let message = "'super' can only be referenced in members of derived classes or object literal expressions.";
            self.report_official(2660, at, message.to_owned());
            return well_known::ERROR;
        }
        let base = self.super_class().and_then(|id| self.classes[id as usize].base);
        let Some(base) = base else {
            let class = self.super_class();
            let at = Span { lo: prop.span.lo, hi: prop.span.lo + rtc_swc::common::BytePos(5) };
            if class.is_some_and(|id| !self.classes[id as usize].derived) {
                let message = "'super' can only be referenced in a derived class.".to_owned();
                self.report_official(2335, at, message);
            } else if class.is_none() && self.this_types.is_empty() {
                let message =
                    "'super' can only be referenced in members of derived classes or object literal expressions.";
                self.report_official(2660, at, message.to_owned());
            } else if class.is_some_and(|id| self.classes[id as usize].extends_null) {
                // The base of `extends null` is `null`: reading a member of it is TS2531.
                self.report_official(2531, at, "Object is possibly 'null'.".to_owned());
            }
            return well_known::ERROR;
        };
        match &prop.prop {
            rtc_swc::ast::SuperProp::Ident(name) => self.member_of_base(base, name),
            rtc_swc::ast::SuperProp::Computed(computed) => {
                self.check_expr(&computed.expr, None);
                well_known::ERROR
            }
        }
    }

    /// The type of `super.name` in a class that extends `base`.
    fn member_of_base(&mut self, base: u32, name: &rtc_swc::ast::IdentName) -> TypeId {
        let arguments = self.base_arguments();
        let instance = self.types.substitute(self.classes[base as usize].instance, &arguments);
        // In a static member `this` is the class, and `super` its superclass.
        let own = self.super_class().map(|id| self.classes[id as usize].value);
        let is_static = matches!(self.this_types.last(), Some(ThisContext::Typed(this)) if Some(*this) == own);
        let base_type = if is_static { self.classes[base as usize].value } else { instance };
        // `super` reads the base's prototype: a field the base defines on its instances is not there.
        if !is_static && self.is_class_field(base, &name.sym) {
            let message = format!(
                "Class field '{}' defined by the parent class is not accessible in the child class via super.",
                name.sym
            );
            self.report_official(2855, name.span, message);
        }
        if !is_static && self.classes[base as usize].abstract_members.contains(&name.sym.to_string()) {
            let class = &self.classes[base as usize].name;
            let message =
                format!("Abstract method '{}' in class '{class}' cannot be accessed via super expression.", name.sym);
            self.report_official(2513, name.span, message);
        }
        // What the base's members say of `this` is said of the object of the class being checked.
        let seen = match self.declared.this_type.filter(|_| !is_static) {
            Some(this) => self.seen_from(base_type, this),
            None => base_type,
        };
        let found = self.property(seen, &name.sym);
        if found.is_none() {
            self.missing_property(base_type, &name.sym, name.span);
        }
        found.unwrap_or(well_known::ERROR)
    }

    /// `object.#name`: the private member, readable only in its class's body (TS18013 elsewhere).
    pub(crate) fn private_member(&mut self, object: TypeId, name: &str, span: Span) -> TypeId {
        let key = format!("#{name}");
        let itself = object;
        let object = self.receiver(object);
        if let Some(ty) = self.lexical_private(object, &key) {
            return ty;
        }
        let property = self.property_info(object, &key).filter(|p| !self.is_inherited_static(object, p.access));
        let Some(property) = property else {
            // An object or a class without it: a copy of an instance, or the instance read for a static (TS2339).
            if matches!(self.types.get(object), Type::Object { .. } | Type::Class(_)) {
                self.missing_property(object, &key, span);
            }
            return well_known::ERROR;
        };
        // A class nested in the owner that declares the same private name hides the owner's (TS18014).
        if let Access::Private(owner) = property.access
            && let Some(position) = self.class_stack.iter().position(|c| *c == owner)
            && self.class_stack[position + 1..].iter().any(|c| self.declares_private(*c, &key))
        {
            let shown = self.types.display(object);
            let message = format!(
                "The property '{key}' cannot be accessed on type '{shown}' within this class because it is shadowed by another private identifier with the same spelling."
            );
            self.report_official(18014, span, message);
            return property.ty;
        }
        if let Access::Private(owner) = property.access
            && !self.class_stack.contains(&owner)
        {
            let class = self.classes[owner as usize].name.clone();
            let message = format!(
                "Property '{key}' is not accessible outside class '{class}' because it has a private identifier."
            );
            self.report(codes::PRIVATE, span, message);
        }
        // A member without a type written has the one its body gives.
        if itself == object && !self.has_error(property.ty) {
            return property.ty;
        }
        self.property(itself, &key).unwrap_or(property.ty)
    }

    /// The private member `key` of an instance of a class that extends one around the point being checked: a private
    /// name is the one of the class it is written in, whatever a subclass declares.
    fn lexical_private(&mut self, object: TypeId, key: &str) -> Option<TypeId> {
        let class = self.class_of(object)?;
        let enclosing = *self.class_stack.iter().rev().find(|id| self.declares_private(**id, key))?;
        if enclosing == class || !self.derives(class, enclosing) {
            return None;
        }
        self.own_property(self.classes[enclosing as usize].instance, key)
    }

    /// Whether a private member with `access` is a static that a class inherits, which it does not have.
    fn is_inherited_static(&self, object: TypeId, access: Access) -> bool {
        matches!((self.types.get(object), access), (Type::Class(id), Access::Private(owner)) if *id != owner)
    }

    /// Whether class `id` declares the private member `key` itself, on its instances or its statics.
    fn declares_private(&self, id: u32, key: &str) -> bool {
        let info = &self.classes[id as usize];
        let own = |p: &Property| p.name == key && p.access == Access::Private(id);
        let instance =
            matches!(self.types.get(info.instance), Type::Object { properties, .. } if properties.iter().any(own));
        instance || info.statics.iter().any(own)
    }

    /// The statics of a class value.
    pub(crate) fn static_member(&self, id: u32, name: &str) -> Option<TypeId> {
        self.classes[id as usize].statics.iter().find(|p| p.name == name).map(|p| p.ty)
    }

    /// The property `name` of an object type, with its access.
    pub(crate) fn property_info(&self, object: TypeId, name: &str) -> Option<Property> {
        match self.types.get(object) {
            Type::Object { properties, .. } => properties.iter().find(|p| p.name == name).cloned(),
            Type::Class(id) => self.classes[*id as usize].statics.iter().find(|p| p.name == name).cloned(),
            Type::Intersection(members) => members.iter().find_map(|m| self.property_info(*m, name)),
            _ => None,
        }
    }

    /// Whether `member` is `this.name` in a constructor of the class that declares it, where a readonly field may
    /// be assigned.
    pub(crate) fn initializing(&self, member: &MemberExpr) -> bool {
        let name = match &member.prop {
            MemberProp::Ident(name) => name.sym.to_string(),
            MemberProp::PrivateName(name) => format!("#{}", name.name),
            MemberProp::Computed(_) => return self.initializing_any(member),
        };
        self.initializing_any(member)
            && self.constructors.last().is_some_and(|id| self.classes[*id as usize].own_fields.contains(&name))
    }

    fn initializing_any(&self, member: &MemberExpr) -> bool {
        matches!(member.obj.as_ref(), Expr::This(_)) && !self.constructors.is_empty()
    }

    /// The instance type of the class `expr` names, for `instanceof`.
    pub(crate) fn instance_of_class(&mut self, expr: &Expr) -> Option<TypeId> {
        let Expr::Ident(ident) = expr else { return None };
        let ty = match self.lookup(&ident.sym) {
            Some(symbol) => self.symbols[symbol].ty,
            None => match self.error_class(ident) {
                Some(class) => class,
                None => self.library_value(&ident.sym)?,
            },
        };
        match self.types.get(ty) {
            Type::Class(id) => Some(self.classes[*id as usize].instance),
            // A value with construct signatures makes what its `prototype` is.
            _ => self.own_property(ty, "prototype"),
        }
    }
}

/// The annotation of the value a setter takes.
fn taken_annotation(setter: &rtc_swc::ast::Function) -> Option<&rtc_swc::ast::TsTypeAnn> {
    match &setter.params.first()?.pat {
        rtc_swc::ast::Pat::Ident(binding) => binding.type_ann.as_deref(),
        _ => None,
    }
}

/// What a setter without an annotation takes: the type `ty` its getter gives.
fn setter_context(ty: TypeId) -> crate::intern::Signature {
    let value = crate::intern::Parameter { name: "value".to_owned(), ty, optional: false, rest: false };
    crate::intern::Signature::new(vec![value], well_known::VOID)
}

/// Whether a field must be given a value: it has none, and is neither optional, static, abstract, declared nor
/// definite. One named by a string or a number is not checked, as in the official compiler.
fn needs_value(prop: &rtc_swc::ast::ClassProp) -> bool {
    let named_by_literal = matches!(prop.key, rtc_swc::ast::PropName::Str(_) | rtc_swc::ast::PropName::Num(_));
    let excused = prop.is_optional || prop.is_static || prop.is_abstract || prop.declare || prop.definite;
    !named_by_literal && prop.value.is_none() && !excused
}

/// The modifiers of a class member that decide what `override` asks of it.
#[derive(Clone, Copy)]
struct Marks {
    is_override: bool,
    is_static: bool,
    kind: MemberKind,
}

/// What a member of a class is to the rules of `override`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MemberKind {
    Concrete,
    Abstract,
    /// Declared without a body or a value, abstract or not.
    Ambient,
}

impl MemberKind {
    fn of(is_abstract: bool, is_ambient: bool) -> Self {
        match (is_ambient, is_abstract) {
            (true, _) => Self::Ambient,
            (false, true) => Self::Abstract,
            (false, false) => Self::Concrete,
        }
    }
}

/// Whether a statement holds a `super(…)` call anywhere outside the functions and classes inside it.
fn calls_super(stmt: &Stmt) -> bool {
    struct Finder(bool);
    impl<'a> crate::walk::Visit<'a> for Finder {
        fn expr(&mut self, expr: &'a Expr) {
            match expr {
                Expr::Call(call) if matches!(call.callee, rtc_swc::ast::Callee::Super(_)) => self.0 = true,
                Expr::Arrow(_) => {}
                _ => crate::walk::walk_expr(self, expr),
            }
        }
        fn function(&mut self, _function: &'a rtc_swc::ast::Function) {}
        fn class(&mut self, _class: &'a Class) {}
    }
    let mut finder = Finder(false);
    crate::walk::Visit::stmt(&mut finder, stmt);
    finder.0
}

/// The field `this.name` (or `this[key]`) names.
pub(crate) fn this_member(member: &MemberExpr) -> Option<String> {
    if !matches!(member.obj.as_ref(), Expr::This(_)) {
        return None;
    }
    match &member.prop {
        MemberProp::Ident(name) => Some(name.sym.to_string()),
        MemberProp::Computed(computed) => match computed.expr.as_ref() {
            Expr::Lit(rtc_swc::ast::Lit::Str(text)) => Some(text.value.to_string_lossy().into_owned()),
            Expr::Lit(rtc_swc::ast::Lit::Num(number)) => prop_name(&rtc_swc::ast::PropName::Num(number.clone())),
            key => computed_name(key),
        },
        MemberProp::PrivateName(name) => Some(format!("#{}", name.name)),
    }
}

/// The fields of `this` a destructuring target writes.
pub(crate) fn this_members_in(pat: &rtc_swc::ast::Pat, out: &mut Vec<String>) {
    use rtc_swc::ast::{ObjectPatProp, Pat};
    match pat {
        Pat::Expr(expr) => {
            if let Expr::Member(member) = expr.as_ref() {
                out.extend(this_member(member));
            }
        }
        Pat::Array(array) => array.elems.iter().flatten().for_each(|e| this_members_in(e, out)),
        Pat::Object(object) => {
            for prop in &object.props {
                match prop {
                    ObjectPatProp::KeyValue(kv) => this_members_in(&kv.value, out),
                    ObjectPatProp::Rest(rest) => this_members_in(&rest.arg, out),
                    ObjectPatProp::Assign(_) => {}
                }
            }
        }
        Pat::Assign(assign) => this_members_in(&assign.left, out),
        Pat::Rest(rest) => this_members_in(&rest.arg, out),
        Pat::Ident(_) | Pat::Invalid(_) => {}
    }
}

/// How a field with a computed name is matched with `this[...]` assignments: its key,
/// a name or a chain of property reads, between brackets.
fn computed_name(expr: &Expr) -> Option<String> {
    fn text(expr: &Expr) -> Option<String> {
        match expr {
            Expr::Ident(ident) => Some(ident.sym.to_string()),
            Expr::Member(member) => match &member.prop {
                MemberProp::Ident(name) => text(&member.obj).map(|object| format!("{object}.{}", name.sym)),
                _ => None,
            },
            _ => None,
        }
    }
    text(expr).map(|text| format!("[{text}]"))
}

/// Whether the return type of a method or a getter comes from its body.
fn infers_return(function: &rtc_swc::ast::Function, kind: MethodKind) -> bool {
    function.return_type.is_none() && function.body.is_some() && kind != MethodKind::Setter
}

/// Whether the class has a getter of the setter's name.
fn has_getter(setter: &rtc_swc::ast::ClassMethod, members: &[ClassMember]) -> bool {
    // A key made by an operation names no member, not even that of the same operation.
    let Some(name) = accessor_name(&setter.key) else { return false };
    let is_same = |key: &rtc_swc::ast::PropName| accessor_name(key).as_ref() == Some(&name);
    members.iter().any(|m| matches!(m, ClassMember::Method(o) if o.kind == MethodKind::Getter && is_same(&o.key)))
}

/// The name of an accessor: its key, or the variable or the member access that a computed one is, as it is written.
pub(crate) fn accessor_name(key: &rtc_swc::ast::PropName) -> Option<String> {
    let rtc_swc::ast::PropName::Computed(computed) = key else { return prop_name(key) };
    let mut names = Vec::new();
    let mut expr = computed.expr.as_ref();
    while let Expr::Member(member) = expr {
        let MemberProp::Ident(name) = &member.prop else { return None };
        names.push(name.sym.to_string());
        expr = &member.obj;
    }
    let Expr::Ident(first) = expr else { return prop_name(key) };
    names.push(first.sym.to_string());
    names.reverse();
    Some(format!("[{}]", names.join(".")))
}

/// The annotation of the parameter of the setter of a getter's name, if it has one.
fn setter_annotation<'a>(
    getter: &rtc_swc::ast::ClassMethod,
    members: &'a [ClassMember],
) -> Option<&'a rtc_swc::ast::TsTypeAnn> {
    let name = prop_name(&getter.key);
    members.iter().find_map(|m| match m {
        ClassMember::Method(o) if o.kind == MethodKind::Setter && prop_name(&o.key) == name => {
            taken_annotation(&o.function)
        }
        _ => None,
    })
}

/// Whether a statement returns a value somewhere, outside nested functions.
pub(crate) fn returns_value(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return(ret) => ret.arg.is_some(),
        Stmt::Throw(_) => true,
        Stmt::Block(block) => block.stmts.iter().any(returns_value),
        Stmt::If(branch) => returns_value(&branch.cons) || branch.alt.as_deref().is_some_and(returns_value),
        Stmt::Try(attempt) => {
            attempt.block.stmts.iter().any(returns_value)
                || attempt.handler.as_ref().is_some_and(|h| h.body.stmts.iter().any(returns_value))
                || attempt.finalizer.as_ref().is_some_and(|f| f.stmts.iter().any(returns_value))
        }
        Stmt::Switch(switch) => switch.cases.iter().flat_map(|c| &c.cons).any(returns_value),
        Stmt::While(l) => returns_value(&l.body),
        Stmt::DoWhile(l) => returns_value(&l.body),
        Stmt::For(l) => returns_value(&l.body),
        Stmt::ForOf(l) => returns_value(&l.body),
        Stmt::ForIn(l) => returns_value(&l.body),
        Stmt::Labeled(l) => returns_value(&l.body),
        _ => false,
    }
}

/// The fields of a class body that are not initialized when `field`'s initializer runs: those
/// declared from it on, and earlier ones with neither an initializer nor a definite assertion.
fn fields_not_yet_initialized(field: Span, body: &[ClassMember]) -> Vec<String> {
    let mut reached = false;
    // The constructor's parameter properties are assigned after every field initializer has run.
    let mut out: Vec<String> = body
        .iter()
        .filter_map(|member| match member {
            ClassMember::Constructor(constructor) => Some(constructor),
            _ => None,
        })
        .flat_map(|constructor| &constructor.params)
        .filter_map(|param| match param {
            ParamOrTsParamProp::TsParamProp(prop) => match &prop.param {
                TsParamPropParam::Ident(binding) => Some(binding.id.sym.to_string()),
                TsParamPropParam::Assign(assign) => match assign.left.as_ref() {
                    rtc_swc::ast::Pat::Ident(binding) => Some(binding.id.sym.to_string()),
                    _ => None,
                },
            },
            ParamOrTsParamProp::Param(_) => None,
        })
        .collect();
    for member in &crate::field_types::with_accessors_as_fields(body) {
        // A `#name` field is read as `this.#name`; one without an initializer holds `undefined` from the start.
        if let ClassMember::PrivateProp(prop) = member
            && !prop.is_static
        {
            reached |= prop.key.span == field;
            if reached {
                out.push(format!("#{}", prop.key.name));
            }
            continue;
        }
        let ClassMember::ClassProp(prop) = member else { continue };
        if prop.is_static {
            continue;
        }
        if prop.key.span() == field {
            reached = true;
        }
        let open = reached || (prop.value.is_none() && !prop.definite && !prop.is_optional && !prop.declare);
        if let Some(name) = prop_name(&prop.key).filter(|_| open) {
            out.push(name);
        }
    }
    out
}

/// The static fields a static initializer or block at `at` reads before they are initialized: those declared at or
/// after it.
fn statics_not_yet_initialized(at: rtc_swc::common::BytePos, body: &[ClassMember]) -> Vec<String> {
    crate::field_types::with_accessors_as_fields(body)
        .iter()
        .filter_map(|member| match member {
            ClassMember::ClassProp(prop) if prop.is_static && prop.span.lo >= at => prop_name(&prop.key),
            ClassMember::PrivateProp(prop) if prop.is_static && prop.span.lo >= at => {
                Some(format!("#{}", prop.key.name))
            }
            ClassMember::AutoAccessor(accessor) if accessor.is_static && accessor.span.lo >= at => {
                match &accessor.key {
                    rtc_swc::ast::Key::Public(key) => prop_name(key),
                    rtc_swc::ast::Key::Private(key) => Some(format!("#{}", key.name)),
                }
            }
            _ => None,
        })
        .collect()
}

/// Whether a parameter is annotated, with a default or not.
fn annotated_param(pat: &rtc_swc::ast::Pat) -> bool {
    match pat {
        rtc_swc::ast::Pat::Ident(binding) => binding.type_ann.is_some(),
        rtc_swc::ast::Pat::Assign(assign) => annotated_param(&assign.left),
        rtc_swc::ast::Pat::Array(array) => array.type_ann.is_some(),
        rtc_swc::ast::Pat::Object(object) => object.type_ann.is_some(),
        _ => true,
    }
}

/// The `break` and `continue` statements of `stmts` whose target is outside them: with a label they do not declare,
/// or without one outside any loop (`break` also outside a `switch`) of theirs.
fn escaping_jumps(stmts: &[Stmt], labels: &mut Vec<String>, in_loop: bool, out: &mut Vec<Span>) {
    for stmt in stmts {
        escaping_jump(stmt, labels, (in_loop, false), out);
    }
}

fn escaping_jump(stmt: &Stmt, labels: &mut Vec<String>, (in_loop, in_switch): (bool, bool), out: &mut Vec<Span>) {
    match stmt {
        Stmt::Break(jump) => {
            if !jump.label.as_ref().map_or(in_loop || in_switch, |l| labels.contains(&l.sym.to_string())) {
                out.push(jump.span);
            }
        }
        Stmt::Continue(jump) => {
            if !jump.label.as_ref().map_or(in_loop, |l| labels.contains(&l.sym.to_string())) {
                out.push(jump.span);
            }
        }
        Stmt::Labeled(labeled) => {
            labels.push(labeled.label.sym.to_string());
            escaping_jump(&labeled.body, labels, (in_loop, in_switch), out);
            labels.pop();
        }
        Stmt::Block(block) => {
            for inner in &block.stmts {
                escaping_jump(inner, labels, (in_loop, in_switch), out);
            }
        }
        Stmt::If(branch) => {
            escaping_jump(&branch.cons, labels, (in_loop, in_switch), out);
            if let Some(alt) = &branch.alt {
                escaping_jump(alt, labels, (in_loop, in_switch), out);
            }
        }
        Stmt::While(_) | Stmt::DoWhile(_) | Stmt::For(_) | Stmt::ForIn(_) | Stmt::ForOf(_) => {
            if let Some(body) = loop_body(stmt) {
                escaping_jump(body, labels, (true, in_switch), out);
            }
        }
        Stmt::Switch(switch) => {
            for case in &switch.cases {
                for inner in &case.cons {
                    escaping_jump(inner, labels, (in_loop, true), out);
                }
            }
        }
        Stmt::Try(attempt) => {
            let blocks = [Some(&attempt.block), attempt.handler.as_ref().map(|h| &h.body), attempt.finalizer.as_ref()];
            for block in blocks.into_iter().flatten() {
                for inner in &block.stmts {
                    escaping_jump(inner, labels, (in_loop, in_switch), out);
                }
            }
        }
        _ => {}
    }
}

/// The body of a loop statement.
fn loop_body(stmt: &Stmt) -> Option<&Stmt> {
    Some(match stmt {
        Stmt::While(l) => &l.body,
        Stmt::DoWhile(l) => &l.body,
        Stmt::For(l) => &l.body,
        Stmt::ForIn(l) => &l.body,
        Stmt::ForOf(l) => &l.body,
        _ => return None,
    })
}

/// Whether `expr` is a name or a chain of property reads on one (`a`, `a.b.c`).
pub(crate) fn is_entity_name(expr: &Expr) -> bool {
    match expr {
        Expr::Ident(_) => true,
        Expr::Member(member) => matches!(member.prop, MemberProp::Ident(_)) && is_entity_name(&member.obj),
        _ => false,
    }
}
