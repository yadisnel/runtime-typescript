//! The types that bodies give, asked for before the checker reaches the body: what a function, a method or a getter
//! without a return type returns, and what the value of a field without a type is. The body is checked then for its
//! type alone, among the names where it is written. One that needs itself on the way has no type: TS7023, or TS7022
//! for a field, where it is declared.

use std::sync::Arc;

use rtc_swc::ast::{
    Class, ClassMember, Decl, Expr, FnDecl, Function, FunctionBody, Key, MethodKind, ObjectLit, Pat, Prop,
    PropOrSpread, Stmt, VarDecl, VarDeclarator,
};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::{Checker, SymbolKind};
use crate::codes;
use crate::intern::{Type, TypeId, well_known};
use crate::literal_accessors::getter_annotation;
use crate::walk::{Visit, walk_expr, walk_stmt};

/// What takes its type from a body.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Inferred {
    /// The function a symbol names.
    Function(usize),
    /// A member of a class, by the class, whether it is static, and its name.
    Member(u32, bool, String),
    /// A method or a getter of an object literal, by its file, where the literal starts, and its name.
    Property(usize, BytePos, String),
}

/// Where a function without a return type is written.
#[derive(Clone, Debug)]
enum Written {
    Declaration(Arc<FnDecl>),
    /// `const f = () => …`.
    Value(Arc<VarDecl>),
}

/// A function without a return type that the checker has not reached.
#[derive(Clone, Debug)]
pub(crate) struct LateFunction {
    written: Written,
    module: usize,
}

/// A class with members that take their type from their bodies.
#[derive(Clone, Debug)]
pub(crate) struct LateClass {
    class: Arc<Class>,
    module: usize,
    /// The scopes open where it is declared.
    depth: usize,
}

/// An object literal whose methods are being checked.
#[derive(Clone, Debug)]
pub(crate) struct LateLiteral {
    pub this: TypeId,
    pub object: Arc<ObjectLit>,
    pub context: Option<TypeId>,
    pub module: usize,
    pub depth: usize,
}

impl Written {
    fn body(&self) -> &[Stmt] {
        match self {
            Self::Declaration(function) => block(function.function.body.as_ref()),
            Self::Value(declaration) => function_value(&declaration.decls[0]).map_or(&[], body_of),
        }
    }
}

/// A body being checked for its type.
#[derive(Clone, Debug)]
struct Running {
    what: Inferred,
    /// The outermost body on the way that this one needs, by its place among those running.
    needs: Option<usize>,
    /// How many functions are being checked around the body, and once it is checked itself.
    around: usize,
    inside: usize,
}

/// The bodies checked before their turn, and those that need themselves.
#[derive(Clone, Debug, Default)]
pub(crate) struct LateReturns {
    functions: std::collections::HashMap<usize, LateFunction>,
    classes: std::collections::HashMap<u32, LateClass>,
    /// The literals whose methods are being checked, innermost last.
    literals: Vec<LateLiteral>,
    /// Where the bodies of the functions being checked return a call of themselves, innermost last.
    bare_calls: Vec<Vec<BytePos>>,
    /// The types found for the methods and the getters of literals.
    properties: std::collections::HashMap<Inferred, TypeId>,
    running: Vec<Running>,
    /// Those found without a type inside a cycle whose outermost body is still being checked, with its place.
    suspects: Vec<(Inferred, usize)>,
    /// Those that need their own type.
    circular: std::collections::HashSet<Inferred>,
    /// Those whose body gives no type for another reason, which is an error of its own.
    untyped: std::collections::HashSet<Inferred>,
    /// The body being checked that the last read names, with the type the read gave.
    pub(crate) named: Option<(Inferred, TypeId)>,
}

impl Checker {
    /// Keeps the declaration of the function `index`, to know what it returns if it is called first.
    pub(crate) fn record_late_function(&mut self, index: usize, declaration: &FnDecl) {
        let function = &declaration.function;
        if function.return_type.is_none() && function.body.is_some() {
            let late = LateFunction { written: Written::Declaration(Arc::new(declaration.clone())), module: self.file };
            self.declared.late_returns.functions.insert(index, late);
        }
    }

    /// Gives the variable `name` what the functions in its value `init` write of their types: their bodies may use it.
    pub(crate) fn know_written_type(&mut self, name: &str, init: &Expr) {
        let is_written = match crate::flow::unparenthesized(init) {
            Expr::Arrow(arrow) => arrow.return_type.is_some(),
            Expr::Fn(function) => function.function.return_type.is_some(),
            Expr::Object(_) | Expr::Array(_) => true,
            _ => false,
        };
        let Some(index) = self.lookup(name).filter(|index| self.symbols[*index].ty == well_known::ERROR) else {
            return;
        };
        if is_written {
            // What is wrong in those types is reported with the value.
            let reported = self.diagnostics.len();
            let ty = self.initializer_type(init);
            self.symbols[index].ty = self.with_expandos(index, ty);
            self.diagnostics.truncate(reported);
        }
    }

    /// Keeps the declaration of the constant `index` when it holds a function, for the same reason.
    pub(crate) fn record_late_value(&mut self, index: usize, declaration: &Arc<VarDecl>) {
        if function_value(&declaration.decls[0]).is_some() {
            let late = LateFunction { written: Written::Value(Arc::clone(declaration)), module: self.file };
            self.declared.late_returns.functions.insert(index, late);
        }
    }

    /// Keeps the declaration of class `id`, to know the types its bodies give if its members are read first.
    pub(crate) fn record_late_class(&mut self, id: u32, class: &Class) {
        if class.body.iter().any(takes_its_type) {
            let late = LateClass { class: Arc::new(class.clone()), module: self.file, depth: self.scopes.len() };
            self.declared.late_returns.classes.insert(id, late);
        }
    }

    /// Gives the function `index` the type its body tells, if its body has not been checked.
    pub(crate) fn type_late_function(&mut self, index: usize) {
        self.declared.late_returns.named = None;
        let symbol = &self.symbols[index];
        let is_declaration = symbol.kind == SymbolKind::Function;
        if self.overloaded.contains(&index) || (!is_declaration && symbol.reached) {
            return;
        }
        let Some(late) = self.declared.late_returns.functions.get(&index).cloned() else { return };
        let what = Inferred::Function(index);
        if !self.begin(&what) {
            let ty = self.symbols[index].ty;
            self.declared.late_returns.named = Some((what, ty));
            return;
        }
        let mut bare = BareCalls { name: self.symbols[index].name.clone(), at: Vec::new() };
        for stmt in late.written.body() {
            bare.stmt(stmt);
        }
        self.declared.late_returns.bare_calls.push(bare.at);
        let declared = self.symbols[index].ty;
        let found = self.in_rounds(&what, true, |c| {
            c.symbols[index].ty = declared;
            c.declared.late_returns.functions.insert(index, late.clone());
            c.check_written(index, &late);
            Some(c.symbols[index].ty)
        });
        self.declared.late_returns.bare_calls.pop();
        // A generator that yields what it yields itself has no type either.
        let found = found.filter(|_| !yields_call_of(late.written.body(), &self.symbols[index].name));
        // A `return` that calls itself needs its own type, whatever else is wrong in what it calls.
        let (body, name) = (late.written.body(), &self.symbols[index].name);
        if found.is_none() && (returns_call_of(body, name) || yields_call_of(body, name)) {
            self.needs_running(&what);
        }
        if let Some(ty) = found {
            self.symbols[index].ty = ty;
        } else if self.declared.late_returns.running.last().is_some_and(|body| body.needs.is_some()) {
            // What a body that needs itself gave names a type that does not exist.
            self.symbols[index].ty = declared;
        }
        let found = found.is_some();
        if !found {
            self.declared.late_returns.functions.insert(index, late);
        }
        self.end(found);
        if found {
            self.declared.late.remove(&index);
        }
    }

    /// Checks the function `index` where it is written, away from the point being checked.
    fn check_written(&mut self, index: usize, late: &LateFunction) {
        let depth = self.symbols[index].depth;
        match &late.written {
            Written::Declaration(function) => {
                self.out_of_turn(late.module, depth, |c| {
                    c.enter_body(true);
                    c.check_function_declaration(function);
                });
            }
            Written::Value(declaration) => {
                // A read of the function inside its body gives what its parameters say.
                if let Some(value) = function_value(&declaration.decls[0]) {
                    self.out_of_turn(late.module, depth, |c| {
                        c.enter_body(true);
                        c.symbols[index].ty = c.initializer_type(value);
                    });
                }
                self.check_late(index, late.module, declaration);
            }
        }
    }

    /// Finds the type the body of a member of class `id` gives it, if it has not been checked.
    /// While it is being checked, the type that stands for it where the read waits.
    pub(crate) fn type_late_member(&mut self, id: u32, is_static: bool, name: &str) -> Option<TypeId> {
        self.declared.late_returns.named = None;
        let what = Inferred::Member(id, is_static, name.to_owned());
        let key = (id, is_static, name.to_owned());
        if self.declared.inferred_members.contains_key(&key) {
            return None;
        }
        let late = self.declared.late_returns.classes.get(&id).cloned()?;
        let own = |c: &Self, member: &ClassMember| {
            takes_its_type(member)
                && c.member_place(member).is_some_and(|(own, own_static, _)| own == name && own_static == is_static)
        };
        let member = late.class.body.iter().find(|member| own(self, member))?;
        if !self.begin(&what) {
            // A method is needed once it is called; a getter or a field, once it is read.
            if is_called(member) {
                self.declared.late_returns.named = Some((what, well_known::ERROR));
            } else if self.waits_for(&what) {
                return Some(self.waiting_value(&what));
            } else {
                self.needs_running(&what);
            }
            return None;
        }
        let found = self.in_rounds(&what, is_called(member), |c| {
            c.declared.inferred_members.remove(&key);
            c.out_of_turn(late.module, late.depth, |c| {
                c.enter_body(is_body(member));
                c.check_member_alone(id, &late.class, member);
            });
            c.declared.inferred_members.get(&key).copied()
        });
        match found {
            Some(ty) => self.declared.inferred_members.insert(key, ty),
            None => self.declared.inferred_members.remove(&key),
        };
        self.end(found.is_some());
        None
    }

    /// Finds the type the body of a method or a getter of the literal whose objects are `this` gives it.
    pub(crate) fn type_late_property(&mut self, this: TypeId, name: &str) -> Option<TypeId> {
        let late = self.declared.late_returns.literals.iter().rev().find(|literal| literal.this == this)?.clone();
        let what = Inferred::Property(late.module, late.object.span.lo, name.to_owned());
        let known = |c: &Self| c.declared.late_returns.properties.get(&what).copied();
        if let Some(ty) = known(self) {
            return Some(ty);
        }
        let prop = late.object.props.iter().find_map(|prop| match prop {
            PropOrSpread::Prop(prop) if literal_key(&late.object, prop).is_some_and(|(own, _)| own == name) => {
                Some(prop)
            }
            _ => None,
        })?;
        let called = matches!(prop.as_ref(), Prop::Method(_));
        if !self.begin(&what) {
            if called {
                self.declared.late_returns.named = Some((what, well_known::ERROR));
            } else if self.waits_for(&what) {
                return Some(self.waiting_value(&what));
            } else {
                self.needs_running(&what);
            }
            return None;
        }
        let found = self.in_rounds(&what, called, |c| {
            let mut found = None;
            c.out_of_turn(late.module, late.depth, |c| {
                c.enter_body(true);
                c.push_this(crate::binder::ThisContext::Typed(this));
                found = c.check_method_property(&late.object, prop, this, late.context);
                c.pop_this();
            });
            found.map(|member| member.ty)
        });
        self.end(found.is_some());
        self.declared.late_returns.properties.extend(found.map(|ty| (what, ty)));
        found
    }

    /// Checks the methods and the accessors of a literal with `check`; meanwhile each may ask for the type of another.
    pub(crate) fn among_properties<R>(&mut self, literal: LateLiteral, check: impl FnOnce(&mut Self) -> R) -> R {
        self.declared.late_returns.literals.push(literal);
        let result = check(self);
        let ended = self.declared.late_returns.literals.pop();
        for (name, at) in
            ended.iter().flat_map(|l| l.object.props.iter().map(move |prop| (l, prop))).filter_map(|(l, prop)| {
                match prop {
                    PropOrSpread::Prop(prop) => literal_key(&l.object, prop),
                    PropOrSpread::Spread(_) => None,
                }
            })
        {
            let Some(literal) = &ended else { continue };
            let what = Inferred::Property(literal.module, literal.object.span.lo, name.clone());
            if self.declared.late_returns.circular.contains(&what) {
                self.report_needs_itself(&name, at, true);
            }
        }
        result
    }

    /// Whether the call at `span`, of a value of type `callee`, is a `return f(…)` of the function `f` whose body is being
    /// checked for its type: it says nothing of that type.
    pub(crate) fn returns_itself(&mut self, callee: TypeId, span: Span) -> bool {
        let late = &mut self.declared.late_returns;
        let named = late.named.as_ref().is_some_and(|(what, ty)| {
            *ty == callee
                && matches!(what, Inferred::Function(_))
                && late.running.last().is_some_and(|r| r.what == *what)
        });
        let bare = named && late.bare_calls.last().is_some_and(|calls| calls.contains(&span.lo));
        if bare {
            late.named = None;
        }
        bare
    }

    /// The call of a value of type `callee`: when the last read named a body being checked, that body is needed. Where
    /// the call waits for a function that the body gives, the callee returns the type that stands for what it gives.
    pub(crate) fn needs_callee(&mut self, callee: TypeId) -> TypeId {
        let Some((what, ty)) = self.declared.late_returns.named.take() else { return callee };
        if ty != callee && matches!(what, Inferred::Function(_)) {
            return callee;
        }
        if self.waits_for(&what)
            && let Some(waiting) = self.waiting_callee(&what, callee)
        {
            return waiting;
        }
        self.needs_running(&what);
        callee
    }

    /// Notes that the innermost body begins: it is a function, or the value of a field.
    fn enter_body(&mut self, is_function: bool) {
        let inside = self.returns.len() + usize::from(is_function);
        if let Some(running) = self.declared.late_returns.running.last_mut() {
            running.inside = inside;
        }
    }

    /// Whether the point being checked is inside a function that the body of `what`, which is being checked, makes: what
    /// that function returns is not needed yet. The bodies on the way have no type of their own while this one has not.
    fn waits_for(&mut self, what: &Inferred) -> bool {
        let functions = self.returns.len();
        let late = &mut self.declared.late_returns;
        let Some(place) = late.running.iter().position(|r| r.what == *what) else { return false };
        let reached = late.running.iter().skip(place + 1).map(|r| r.around).chain([functions]);
        let waits = late.running[place..].iter().zip(reached).any(|(body, reached)| reached > body.inside);
        if waits {
            let on_the_way = late.running.iter_mut().skip(place + 1).map(|body| {
                body.needs = Some(body.needs.map_or(place, |needs| needs.min(place)));
                body.what.clone()
            });
            self.declared.recursive_returns.given.entry(what.clone()).or_default().extend(on_the_way);
        }
        waits
    }

    /// Marks bodies whose type needs one that is circular: they are too.
    pub(crate) fn circular_through(&mut self, bodies: impl IntoIterator<Item = Inferred>) {
        self.declared.late_returns.circular.extend(bodies);
    }

    /// What the body `what` was found to give, by the function or the member it belongs to.
    pub(crate) fn given_by(&self, what: &Inferred) -> Option<TypeId> {
        match what {
            Inferred::Function(index) => Some(self.symbols[*index].ty),
            Inferred::Member(id, is_static, name) => {
                self.declared.inferred_members.get(&(*id, *is_static, name.clone())).copied()
            }
            Inferred::Property(..) => self.declared.late_returns.properties.get(what).copied(),
        }
    }

    /// Lets the bodies that found no type inside the innermost one be checked again.
    pub(crate) fn retry_inside(&mut self) {
        let late = &mut self.declared.late_returns;
        let place = late.running.len().saturating_sub(1);
        late.suspects.retain(|(_, at)| *at < place);
        if let Some(running) = late.running.last_mut() {
            running.needs = running.needs.filter(|needs| *needs < place);
        }
    }

    /// Whether the body of `what` is to be checked now: not while it is, nor when it has no type to give.
    fn begin(&mut self, what: &Inferred) -> bool {
        let around = self.returns.len();
        let late = &mut self.declared.late_returns;
        let known = late.circular.contains(what) || late.untyped.contains(what);
        let open = late.running.iter().any(|r| r.what == *what) || late.suspects.iter().any(|(s, _)| s == what);
        if !known && !open {
            late.running.push(Running { what: what.clone(), needs: None, around, inside: usize::MAX });
        }
        !known && !open
    }

    /// Marks the bodies between the innermost one and `what`: each needs what it gives.
    pub(crate) fn needs_running(&mut self, what: &Inferred) {
        let late = &mut self.declared.late_returns;
        let running = late.running.iter().position(|r| r.what == *what);
        let suspect = || late.suspects.iter().find(|(s, _)| s == what).map(|(_, place)| *place);
        let Some(outermost) = running.or_else(suspect) else { return };
        for body in late.running.iter_mut().skip(outermost) {
            body.needs = Some(body.needs.map_or(outermost, |needs| needs.min(outermost)));
        }
    }

    /// Ends the innermost body, which gave a type or not.
    fn end(&mut self, found: bool) {
        let late = &mut self.declared.late_returns;
        let Some(ended) = late.running.pop() else { return };
        let place = late.running.len();
        match ended.needs {
            // The outermost body of the cycle: without it having a type, no body of the cycle has one.
            Some(outermost) if outermost >= place => {
                let (inside, others) = std::mem::take(&mut late.suspects).into_iter().partition(|(_, at)| *at >= place);
                late.suspects = others;
                if !found {
                    let inside: Vec<(Inferred, usize)> = inside;
                    late.circular.extend(inside.into_iter().map(|(what, _)| what));
                    late.circular.insert(ended.what);
                }
            }
            Some(outermost) if !found => late.suspects.push((ended.what, outermost)),
            None if !found => {
                late.untyped.insert(ended.what);
            }
            _ => {}
        }
    }

    /// Checks one member of a class, for the type its body gives it.
    fn check_member_alone(&mut self, id: u32, class: &Class, member: &ClassMember) {
        let generic = self.class_generic(id, class);
        let this = self.this_type(generic);
        self.with_type_params(class.type_params.as_deref(), |c| {
            c.with_this_type(Some(this), |c| {
                let computed_name_of = c.computed_name_of.take();
                let in_computed_name = std::mem::take(&mut c.declared.in_computed_name);
                c.class_stack.push(id);
                c.check_class_member(id, member, &class.body);
                c.class_stack.pop();
                c.declared.in_computed_name = in_computed_name;
                c.computed_name_of = computed_name_of;
            });
        });
    }

    /// The name of a member, whether it is static, and where its name is written.
    fn member_place(&self, member: &ClassMember) -> Option<(String, bool, Span)> {
        Some(match member {
            ClassMember::Method(m) => (self.class_key_name(&m.key)?, m.is_static, m.key.span()),
            ClassMember::PrivateMethod(m) => (format!("#{}", m.key.name), m.is_static, m.key.span),
            ClassMember::ClassProp(p) => (self.class_key_name(&p.key)?, p.is_static, p.key.span()),
            ClassMember::PrivateProp(p) => (format!("#{}", p.key.name), p.is_static, p.key.span),
            ClassMember::AutoAccessor(a) => match &a.key {
                Key::Public(key) => (self.class_key_name(key)?, a.is_static, key.span()),
                Key::Private(key) => (format!("#{}", key.name), a.is_static, key.span),
            },
            _ => return None,
        })
    }

    /// TS7023 at a member, or TS7022 at a field, whose body needs its own type.
    pub(crate) fn check_member_cycle(&mut self, id: u32, member: &ClassMember) {
        if !takes_its_type(member) {
            return;
        }
        let Some((name, is_static, at)) = self.member_place(member) else { return };
        if self.declared.late_returns.circular.contains(&Inferred::Member(id, is_static, name.clone())) {
            let function = match member {
                ClassMember::Method(m) => Some(&m.function),
                ClassMember::PrivateMethod(m) => Some(&m.function),
                _ => None,
            };
            self.report_needs_itself(&name, at, function.is_some());
            self.report_carriers(function.map_or(&[], |f| block(f.body.as_ref())));
        }
    }

    /// TS7023 at a function whose body needs what it returns, once the body has been checked in its turn.
    pub(crate) fn check_function_cycle(&mut self, index: usize, name: &rtc_swc::ast::Ident, body: &[Stmt]) {
        self.declared.late_returns.functions.remove(&index);
        if self.declared.late_returns.circular.contains(&Inferred::Function(index)) {
            self.report_needs_itself(&name.sym, name.span, true);
            self.report_carriers(body);
        }
    }

    /// TS7022 at the variables without a type that carry to a `return` of `body` what the body itself returns.
    fn report_carriers(&mut self, body: &[Stmt]) {
        let mut found = Carriers::default();
        for stmt in body {
            found.stmt(stmt);
        }
        let mut returned = std::mem::take(&mut found.returned);
        while let Some(name) = returned.pop() {
            let Some(at) = found.variables.iter().position(|(own, ..)| *own == name) else { continue };
            let (name, span, value) = found.variables.swap_remove(at);
            if calls_something(value) && self.ir.type_of(self.file, value).is_some_and(|ty| self.has_error(ty)) {
                self.report_needs_itself(&name, span, is_function(value));
                Names(&mut returned).expr(value);
            }
        }
    }

    pub(crate) fn report_needs_itself(&mut self, name: &str, at: Span, returns: bool) {
        let (official, message) = if returns {
            (
                7023,
                format!(
                    "'{name}' implicitly has return type 'any' because it does not have a return type annotation and is referenced directly or indirectly in one of its return expressions."
                ),
            )
        } else {
            (
                7022,
                format!(
                    "'{name}' implicitly has type 'any' because it does not have a type annotation and is referenced directly or indirectly in its own initializer."
                ),
            )
        };
        self.report_numbered(codes::IMPLICIT_ANY, official, at, message);
    }

    /// The type a value of the class type `ty` has once the bodies of the class have been asked for the types they
    /// give its members; `ty` itself when they add none.
    pub(crate) fn with_late_members(&mut self, ty: TypeId) -> TypeId {
        let object = self.types.expand(ty);
        let Type::Object { properties, calls } = self.types.get(object) else { return ty };
        if self.own_property(object, crate::inferred_members::CLASS).is_none() {
            return ty;
        }
        let (mut properties, calls) = (properties.clone(), calls.clone());
        let mut changed = false;
        for property in &mut properties {
            if self.has_error(property.ty)
                && let Some(found) = self.inferred_member(object, &property.name)
            {
                changed |= found != property.ty;
                property.ty = found;
            }
        }
        if !changed {
            return ty;
        }
        let name = self.types.name(object).map(str::to_owned);
        let complete = self.types.intern(Type::Object { properties, calls });
        if let Some(name) = name {
            self.types.set_name(complete, &name);
        }
        complete
    }
}

/// The names each `return` of a body reads, and its variables without a type: name, place and value.
#[derive(Default)]
struct Carriers<'a> {
    returned: Vec<String>,
    variables: Vec<(String, Span, &'a Expr)>,
}

impl<'a> Visit<'a> for Carriers<'a> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Return(returned) = stmt {
            returned.arg.iter().for_each(|value| Names(&mut self.returned).expr(value));
        }
        if let Stmt::Decl(Decl::Var(var)) = stmt {
            for declarator in &var.decls {
                if let (Pat::Ident(name), Some(value)) = (&declarator.name, &declarator.init)
                    && name.type_ann.is_none()
                {
                    self.variables.push((name.id.sym.to_string(), name.id.span, value));
                }
            }
        }
        walk_stmt(self, stmt);
    }

    fn expr(&mut self, _: &'a Expr) {}

    fn function(&mut self, _: &'a Function) {}
}

/// Whether what a `return` of `body` calls reads `name`, itself or through a variable without a type.
fn returns_call_of(body: &[Stmt], name: &str) -> bool {
    let mut found = Carriers::default();
    let mut called = CalledNames::default();
    for stmt in body {
        found.stmt(stmt);
        called.stmt(stmt);
    }
    while let Some(read) = called.0.pop() {
        if read == name {
            return true;
        }
        if let Some(at) = found.variables.iter().position(|(own, ..)| *own == read) {
            let (.., value) = found.variables.swap_remove(at);
            Names(&mut called.0).expr(value);
        }
    }
    false
}

/// The names that what the `return`s of a body call read.
#[derive(Default)]
struct CalledNames(Vec<String>);

impl<'a> Visit<'a> for CalledNames {
    fn stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Return(returned) = stmt
            && let Some(Expr::Call(call)) = returned.arg.as_deref().map(crate::flow::unparenthesized)
            && let rtc_swc::ast::Callee::Expr(callee) = &call.callee
        {
            Names(&mut self.0).expr(callee);
        }
        walk_stmt(self, stmt);
    }

    fn expr(&mut self, _: &'a Expr) {}

    fn function(&mut self, _: &'a Function) {}
}

/// Whether a `yield` of `body` gives what a call of the function `name` gives, or `yield*` goes through it.
fn yields_call_of(body: &[Stmt], name: &str) -> bool {
    struct Yields<'n>(&'n str, bool);
    impl<'a> Visit<'a> for Yields<'_> {
        fn expr(&mut self, expr: &'a Expr) {
            if let Expr::Yield(yielded) = expr
                && let Some(value) = yielded.arg.as_deref()
            {
                let mut calls = Calls { name: Some(self.0), found: false };
                calls.expr(value);
                self.1 |= calls.found;
            }
            if !is_function(expr) {
                walk_expr(self, expr);
            }
        }

        fn function(&mut self, _: &'a Function) {}
    }
    let mut yields = Yields(name, false);
    for stmt in body {
        yields.stmt(stmt);
    }
    yields.1
}

/// Whether `value` calls something, in a function it makes too.
fn calls_something(value: &Expr) -> bool {
    let mut calls = Calls { name: None, found: false };
    calls.expr(value);
    calls.found
}

/// Finds a call: of the function `name` outside the functions an expression makes, or of anything anywhere.
struct Calls<'n> {
    name: Option<&'n str>,
    found: bool,
}

impl<'a> Visit<'a> for Calls<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr
            && let rtc_swc::ast::Callee::Expr(callee) = &call.callee
        {
            let is_named = |name: &str| matches!(callee.as_ref(), Expr::Ident(called) if *called.sym == *name);
            self.found |= self.name.is_none_or(is_named);
        }
        if self.name.is_none() || !is_function(expr) {
            walk_expr(self, expr);
        }
    }
}

/// Where a body calls the function `name` as all that a `return` gives.
struct BareCalls {
    name: String,
    at: Vec<BytePos>,
}

impl<'a> Visit<'a> for BareCalls {
    fn stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Return(returned) = stmt
            && let Some(value) = &returned.arg
        {
            let value = match crate::flow::unparenthesized(value) {
                Expr::Await(awaited) => crate::flow::unparenthesized(&awaited.arg),
                value => value,
            };
            if let Expr::Call(call) = value
                && let rtc_swc::ast::Callee::Expr(callee) = &call.callee
                && matches!(callee.as_ref(), Expr::Ident(name) if *name.sym == *self.name)
            {
                self.at.push(call.span.lo);
            }
        }
        walk_stmt(self, stmt);
    }

    fn expr(&mut self, _: &'a Expr) {}

    fn function(&mut self, _: &'a Function) {}
}

/// The names an expression reads.
struct Names<'n>(&'n mut Vec<String>);

impl<'a> Visit<'a> for Names<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Ident(name) = expr {
            self.0.push(name.sym.to_string());
        }
        walk_expr(self, expr);
    }
}

/// The statements of a function's body.
pub(crate) fn block(body: Option<&FunctionBody>) -> &[Stmt] {
    body.map_or(&[], |body| &body.stmts)
}

/// The statements a function value runs; none for an arrow that is one expression.
pub(crate) fn body_of(function: &Expr) -> &[Stmt] {
    match crate::flow::unparenthesized(function) {
        Expr::Fn(function) => block(function.function.body.as_ref()),
        Expr::Arrow(arrow) => match arrow.body.as_ref() {
            rtc_swc::ast::ArrowFunctionBody::FunctionBody(block) => &block.stmts,
            rtc_swc::ast::ArrowFunctionBody::Expr(_) => &[],
        },
        _ => &[],
    }
}

/// The function a constant without an annotation holds, if it says nothing of what it returns.
fn function_value(declarator: &VarDeclarator) -> Option<&Expr> {
    let init = declarator.init.as_deref()?;
    let open = match crate::flow::unparenthesized(init) {
        Expr::Arrow(arrow) => arrow.return_type.is_none(),
        Expr::Fn(function) => function.function.return_type.is_none(),
        _ => false,
    };
    (open && crate::check_decl::pattern_annotation(&declarator.name).is_none()).then_some(init)
}

/// Whether a value is written as a function.
fn is_function(value: &Expr) -> bool {
    matches!(crate::flow::unparenthesized(value), Expr::Arrow(_) | Expr::Fn(_))
}

/// The name of a method or a getter of a literal without a return type, and where it is written.
fn literal_key(object: &ObjectLit, prop: &Prop) -> Option<(String, Span)> {
    let (key, open) = match prop {
        Prop::Method(m) => (&m.key, m.function.return_type.is_none()),
        Prop::Getter(g) => (&g.key, getter_annotation(object, g).is_none()),
        _ => return None,
    };
    Some((crate::classes::prop_name(key).filter(|_| open)?, key.span()))
}

/// Whether a member has no type written and a body or a value to take it from.
fn takes_its_type(member: &ClassMember) -> bool {
    let function = match member {
        ClassMember::Method(m) if m.kind != MethodKind::Setter => &m.function,
        ClassMember::PrivateMethod(m) if m.kind != MethodKind::Setter => &m.function,
        ClassMember::ClassProp(p) => return p.type_ann.is_none() && p.value.is_some(),
        ClassMember::PrivateProp(p) => return p.type_ann.is_none() && p.value.is_some(),
        ClassMember::AutoAccessor(a) => return a.type_ann.is_none() && a.value.is_some(),
        _ => return false,
    };
    function.return_type.is_none() && function.body.is_some()
}

/// Whether what gives a member its type is a function, and not the value of a field.
fn is_body(member: &ClassMember) -> bool {
    matches!(member, ClassMember::Method(_) | ClassMember::PrivateMethod(_))
}

/// Whether a member gives its type when it is called, and not when it is read.
fn is_called(member: &ClassMember) -> bool {
    match member {
        ClassMember::Method(m) => m.kind == MethodKind::Method,
        ClassMember::PrivateMethod(m) => m.kind == MethodKind::Method,
        _ => false,
    }
}
