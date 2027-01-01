//! The statics of a class: its fields are globals of the module, or fields of the environment of a class
//! declared in a function; its methods and accessors are functions. A subclass reads those of its ancestors until the
//! program writes one through it, which gives it a field of its own.

use rtc_analysis::model::{ClassId, key_name};
use rtc_analysis::uses::NameUse;
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{ClassMember, Expr, Key};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::TypeId;
use rtc_types::ir::SymbolId;

use crate::calls::Arguments;
use crate::class_env::ClassRef;
use crate::classes::{Callable, Member};
use crate::context::{FunctionCx, Lower, ModuleCx, Receiver, Scope};

/// Where a static field is.
#[derive(Clone, Copy, Debug)]
enum StaticPlace {
    Global(u32),
    /// A field of the environment of its class.
    Field(Value, u32),
}

/// The value of a static field, and whether the class has the field, for one it can inherit.
struct StaticField {
    place: StaticPlace,
    ty: Type,
    owned: Option<StaticPlace>,
}

/// A static function, with the class whose environment it takes.
#[derive(Clone, Debug)]
pub(crate) struct StaticFunction {
    pub callable: Callable,
    takes: ClassId,
}

/// The names of the globals of the static field `name` of a class: its value, and whether the class has it.
fn cell_names(name: &str) -> [String; 2] {
    [format!("@static.{name}"), format!("@static.{name}.@own")]
}

impl ModuleCx<'_> {
    /// The static fields `class` declares, with their initializers, in order.
    fn declared_statics(&self, class: ClassId) -> Vec<(Option<String>, Option<&Expr>, Span)> {
        let Some(ast) = self.class_ast(class) else { return Vec::new() };
        let file = self.program().classes[class].file;
        let model = self.shared.model;
        let fields = ast.body.iter().filter_map(|member| {
            let (name, value) = match member {
                ClassMember::ClassProp(p) if p.is_static && !p.declare => (key_name(model, file, &p.key), &p.value),
                ClassMember::PrivateProp(p) if p.is_static => (Some(format!("#{}", p.key.name)), &p.value),
                ClassMember::AutoAccessor(a) if a.is_static => match &a.key {
                    Key::Private(name) => (Some(format!("#{}", name.name)), &a.value),
                    Key::Public(key) => (key_name(model, file, key), &a.value),
                },
                _ => return None,
            };
            Some((name, value.as_deref(), member.span()))
        });
        fields.collect()
    }

    /// The class that declares the static field `name` of `class`, itself or an ancestor.
    fn field_owner(&self, class: ClassId, name: &str) -> Option<ClassId> {
        let declares = |c: &ClassId| self.declared_statics(*c).iter().any(|(n, ..)| n.as_deref() == Some(name));
        self.shared.model.ancestry(class).iter().copied().find(declares)
    }

    fn static_type(&mut self, class: ClassId, name: &str, span: Span) -> Lower<Type> {
        let Some(property) = self.program().classes[class].statics.iter().find(|p| p.name == name) else {
            return self.fail(span, format!("the static member `{name}`"));
        };
        let ty = self.value_type(property.ty, span)?;
        Ok(if property.optional { self.union(&[ty, Type::Undefined]) } else { ty })
    }

    /// The names of the static fields that `class` inherits and the program may write through it.
    fn overwritten(&self, class: ClassId) -> Vec<String> {
        let own = self.declared_statics(class);
        let mut out: Vec<String> = Vec::new();
        for ancestor in self.shared.model.ancestry(class).iter().copied().skip(1) {
            for name in self.declared_statics(ancestor).into_iter().filter_map(|(name, ..)| name) {
                let known = own.iter().any(|(n, ..)| n.as_ref() == Some(&name)) || out.contains(&name);
                if !known && self.shared.written_statics.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    /// The fields that the environment of `class` has for its statics.
    pub fn static_cells(&mut self, class: ClassId, span: Span) -> Lower<Vec<(String, Type)>> {
        let mut out = Vec::new();
        let own: Vec<String> = self.declared_statics(class).into_iter().filter_map(|(name, ..)| name).collect();
        for name in own {
            let [value, _] = cell_names(&name);
            out.push((value, self.static_type(class, &name, span)?));
        }
        for name in self.overwritten(class) {
            let [value, owned] = cell_names(&name);
            out.push((value, self.static_type(class, &name, span)?));
            out.push((owned, Type::I1));
        }
        Ok(out)
    }

    /// Whether `class`, or an ancestor, declares a static member `name`.
    pub fn has_static(&self, class: ClassId, name: &str) -> bool {
        let declares = |member| self.static_owner(class, member).is_some();
        self.field_owner(class, name).is_some()
            || [Member::method(name), Member::getter(name), Member::setter(name)].into_iter().any(declares)
    }

    /// Whether the static method `member` of `class`, which declares it, uses `this`, itself or in an arrow.
    pub fn uses_static_this(&self, class: ClassId, member: Member<'_>) -> bool {
        let info = self.shared.model.classes[class].as_ref();
        let methods = info.into_iter().flat_map(|info| &info.methods).filter(|m| m.is_static);
        let mut own = methods.filter(|m| m.name == member.name && m.kind == member.kind).filter_map(|m| m.function);
        own.any(|id| self.shared.model.uses_this(id))
    }

    /// The static function `member` that a call through `class` runs, looked for from its ancestor `from` on. One that
    /// uses `this` has a copy for each class that inherits it, since `this` is the class of the call.
    pub fn static_function(
        &mut self,
        (class, from): (ClassId, ClassId),
        member: Member<'_>,
        span: Span,
    ) -> Lower<Option<StaticFunction>> {
        let Some(owner) = self.static_owner(from, member) else { return Ok(None) };
        let mut callable = self.static_member(owner, member, span)?;
        let takes = if self.uses_static_this(owner, member) { class } else { owner };
        if takes != owner {
            callable.name = self.copy_name(&callable.name, class);
            callable = self.outside(owner, callable);
        }
        Ok(Some(StaticFunction { callable, takes }))
    }

    /// The name of the copy of the static function `name` whose `this` is `class`.
    fn copy_name(&self, name: &str, class: ClassId) -> String {
        format!("{name}.@of.{}", self.shared.instances.class_names[class])
    }

    /// The classes, besides `class`, that a copy of its static function `member` is for: those that inherit it and
    /// that the program names to reach a static of theirs or of an ancestor with this name, or as a value, which may be
    /// the receiver of `call`, `apply` or `bind`.
    pub fn copies(&self, class: ClassId, member: Member<'_>) -> Vec<ClassId> {
        if !self.uses_static_this(class, member) {
            return Vec::new();
        }
        let model = self.shared.model;
        let used = |c: ClassId, name: Option<&str>| {
            let is_class = |ty| self.program().class_held(&self.program().types, ty) == Some(c);
            let uses = model.uses.iter().chain(model.binding_uses.values()).flat_map(|u| &u.members);
            uses.into_iter().any(|m| name.is_none_or(|name| m.name == name) && m.receiver.is_some_and(is_class))
        };
        let given = |c: ClassId| {
            let mut names = model.uses.iter().chain(model.binding_uses.values()).flat_map(|u| &u.names);
            names.any(|(symbol, how)| *how == NameUse::Value && model.class_of(*symbol) == Some(c))
        };
        let inherits = |c: &ClassId| *c != class && model.ancestry(*c).contains(&class);
        let wanted = |c: &ClassId| {
            (used(*c, None) || given(*c)) && model.ancestry(*c).iter().any(|above| used(*above, Some(member.name)))
        };
        (0..model.classes.len()).filter(inherits).filter(wanted).collect()
    }
}

impl FunctionCx<'_, '_> {
    /// The class whose static members `expr` has: the one it stands for, or the only one that it can hold.
    pub fn class_with_statics(&mut self, expr: &Expr) -> Lower<Option<ClassRef>> {
        let named = self.class_value(expr)?;
        Ok(named.or_else(|| self.class_held(crate::exprs::bare(expr))))
    }

    /// The class `expr` stands for: its name, or `this` in a static member.
    pub fn class_value(&mut self, expr: &Expr) -> Lower<Option<ClassRef>> {
        let expr = crate::exprs::bare(expr);
        if let Expr::This(_) = expr {
            let Some(scope) = self.scope.filter(|s| s.is_static) else { return Ok(None) };
            let environment = self.this_object();
            return Ok(Some(ClassRef { class: scope.class, environment }));
        }
        let Some(symbol) = self.cx.named(expr) else { return Ok(None) };
        let Some(class) = self.cx.shared.model.class_of(symbol) else { return Ok(None) };
        if self.cx.is_local_class(class) {
            let environment = Some(self.read(symbol, expr.span())?);
            return Ok(Some(ClassRef { class, environment }));
        }
        self.check_class(class, symbol);
        Ok(Some(ClassRef { class, environment: None }))
    }

    /// The class that `expr`, a name or `this`, holds when its type says which one it is: a class of the program without
    /// subclasses, since the value may be one of them. A class declared inside a function is another one in each call.
    fn class_held(&self, expr: &Expr) -> Option<ClassRef> {
        if !matches!(expr, Expr::Ident(_) | Expr::This(_)) {
            return None;
        }
        self.only_class(self.checked(expr).ok()?)
    }

    /// The class that a value of type `held` is, when it can be no other.
    pub fn only_class(&self, held: TypeId) -> Option<ClassRef> {
        let class = self.cx.program().class_held(&self.cx.shared.types.borrow(), held)?;
        let model = self.cx.shared.model;
        let inherits = |other: ClassId| other != class && model.ancestry(other).contains(&class);
        let is_open = self.cx.is_local_class(class) || (0..model.classes.len()).any(inherits);
        (!is_open).then_some(ClassRef { class, environment: None })
    }

    /// Throws `ERR_TDZ` when the declaration of `class` did not run. The code of the class sees its own binding, which
    /// has a value before the statics run.
    fn check_class(&mut self, class: ClassId, symbol: SymbolId) {
        if !self.cx.shared.late.contains(&symbol) || self.scope.is_some_and(|s| s.home == class) {
            return;
        }
        let ready = self.class_flag(symbol);
        let ready = self.body.emit(Op::LoadGlobal(ready), Type::I1);
        self.check_ready(ready, &self.cx.symbol_name(symbol));
    }

    fn class_flag(&mut self, symbol: SymbolId) -> u32 {
        let external = self.cx.program().symbols[symbol].file != self.cx.file;
        let name = format!("{}.@ready", self.cx.global_name(symbol));
        self.cx.global(name, Type::I1, external)
    }

    /// Runs the declaration of `class`, held by the binding `symbol` if it has one: its static fields and blocks, in
    /// order.
    pub fn define_class(&mut self, class: ClassId, symbol: Option<SymbolId>, span: Span) -> Lower<ClassRef> {
        let environment = if self.cx.is_local_class(class) { Some(self.new_environment(class, span)?) } else { None };
        let of = ClassRef { class, environment };
        let scope = self.scope.replace(Scope { class, home: class, key: None, is_static: true });
        let this = std::mem::replace(&mut self.this, environment.map(Receiver::Value));
        let done = self.run_statics(of);
        self.this = this;
        self.scope = scope;
        done?;
        match (symbol, environment) {
            (Some(symbol), Some(environment)) => self.define(symbol, environment, span)?,
            (Some(symbol), None) if self.cx.shared.late.contains(&symbol) => {
                let (global, value) = (self.class_flag(symbol), self.boolean(true));
                self.body.effect(Op::StoreGlobal { global, value });
            }
            _ => {}
        }
        Ok(of)
    }

    fn run_statics(&mut self, of: ClassRef) -> Lower<()> {
        let Some(ast) = self.cx.class_ast(of.class) else { return Ok(()) };
        let mut fields = self.cx.declared_statics(of.class).into_iter().map(|(name, ..)| name).collect::<Vec<_>>();
        fields.reverse();
        for member in &ast.body {
            let value = match member {
                ClassMember::ClassProp(p) if p.is_static && !p.declare => &p.value,
                ClassMember::PrivateProp(p) if p.is_static => &p.value,
                ClassMember::AutoAccessor(a) if a.is_static => &a.value,
                ClassMember::StaticBlock(block) => {
                    self.block(&block.body.stmts)?;
                    continue;
                }
                _ => continue,
            };
            let Some(Some(name)) = fields.pop() else { return self.fail(member.span(), "a computed key") };
            let ty = self.cx.static_type(of.class, &name, member.span())?;
            let value = match value {
                Some(value) => self.expr(value)?,
                None if self.cx.members(&ty).contains(&Type::Undefined) => self.undefined(),
                None => continue,
            };
            let field = self.static_field(of, &name, member.span())?;
            let value = self.fitted(value, &field.ty, member.span())?;
            self.write_place(field.place, value);
        }
        Ok(())
    }

    /// The static field `name` that `of` declares, or that it has of its own once the program writes it.
    fn static_field(&mut self, of: ClassRef, name: &str, span: Span) -> Lower<StaticField> {
        let ty = self.cx.static_type(of.class, name, span)?;
        let inherited = self.cx.field_owner(of.class, name) != Some(of.class);
        let [value, owned] = cell_names(name);
        let place = self.static_place(of, &value, &ty)?;
        let owned = if inherited { Some(self.static_place(of, &owned, &Type::I1)?) } else { None };
        Ok(StaticField { place, ty, owned })
    }

    fn static_place(&mut self, of: ClassRef, name: &str, ty: &Type) -> Lower<StaticPlace> {
        if let Some(environment) = of.environment {
            let (holder, field) = self.environment_cell(of.class, environment, name)?;
            return Ok(StaticPlace::Field(holder, field));
        }
        let external = self.cx.program().classes[of.class].file != self.cx.file;
        let name = format!("{}.{name}", self.cx.shared.instances.class_names[of.class]);
        Ok(StaticPlace::Global(self.cx.global(name, ty.clone(), external)))
    }

    fn read_place(&mut self, place: StaticPlace, ty: &Type) -> Value {
        match place {
            StaticPlace::Global(global) => self.body.emit(Op::LoadGlobal(global), ty.clone()),
            StaticPlace::Field(object, field) => self.load_field(object, field, ty.clone()),
        }
    }

    fn write_place(&mut self, place: StaticPlace, value: Value) {
        match place {
            StaticPlace::Global(global) => self.body.effect(Op::StoreGlobal { global, value }),
            StaticPlace::Field(object, field) => self.store_field(object, field, value),
        }
    }

    /// The value of the static field `name` of `of`, which `owner` declares, as a `ty`.
    fn read_static_field(
        &mut self,
        of: ClassRef,
        owner: ClassId,
        (name, ty): (&str, &Type),
        span: Span,
    ) -> Lower<Value> {
        if of.class == owner || !self.cx.shared.written_statics.contains(name) {
            let of = self.ancestor(of, owner, span)?;
            let field = self.static_field(of, name, span)?;
            let value = self.read_place(field.place, &field.ty);
            return self.convert(value, ty, span);
        }
        let field = self.static_field(of, name, span)?;
        let (own, above) = (self.body.block(), self.body.block());
        let (join, out) = self.join(ty.clone());
        let has_own = match field.owned {
            Some(place) => self.read_place(place, &Type::I1),
            None => self.boolean(true),
        };
        self.body.branch(has_own, own, above);
        self.body.go_to(own);
        let value = self.read_place(field.place, &field.ty);
        let value = self.convert(value, ty, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(above);
        let base = self.base_of(of, span)?;
        let value = self.read_static_field(base, owner, (name, ty), span)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    pub fn read_static(&mut self, of: ClassRef, name: &str, span: Span) -> Lower<Value> {
        if let Some(owner) = self.cx.field_owner(of.class, name) {
            let ty = self.cx.static_type(of.class, name, span)?;
            return self.read_static_field(of, owner, (name, &ty), span);
        }
        if let Some(getter) = self.cx.static_function((of.class, of.class), Member::getter(name), span)? {
            return self.call_static_function(of, &getter, Vec::new(), span);
        }
        if self.cx.static_owner(of.class, Member::method(name)).is_some() {
            return self.static_method_value((of, of.class), name, false, span);
        }
        // Only a setter: a read gives `undefined`.
        Ok(self.undefined())
    }

    pub fn write_static(&mut self, of: ClassRef, name: &str, value: Value, span: Span) -> Lower<()> {
        if self.cx.field_owner(of.class, name).is_some() {
            let field = self.static_field(of, name, span)?;
            let value = self.fitted(value, &field.ty, span)?;
            self.write_place(field.place, value);
            if let Some(owned) = field.owned {
                let value = self.boolean(true);
                self.write_place(owned, value);
            }
            return Ok(());
        }
        let Some(setter) = self.cx.static_function((of.class, of.class), Member::setter(name), span)? else {
            return self.fail(span, format!("the static member `{name}`"));
        };
        let args = self.passed(&[value], setter.callable.own_params(), span)?;
        self.call_static_function(of, &setter, args, span).map(|_| ())
    }

    /// Calls `function`, a static function of `of`, with the environment it takes.
    pub fn call_static_function(
        &mut self,
        of: ClassRef,
        function: &StaticFunction,
        args: Vec<Value>,
        span: Span,
    ) -> Lower<Value> {
        let class = self.ancestor(of, function.takes, span)?;
        let args = class.environment.into_iter().chain(args).collect();
        let name = function.callable.name.clone();
        Ok(self.call_op(Op::Call { function: name, args }, function.callable.signature.ret.clone()))
    }

    /// The call of the static method `method` of `of`, looked for from its ancestor `from` on; none when it is not a
    /// method.
    pub fn call_static(
        &mut self,
        of: ClassRef,
        from: ClassId,
        method: Member<'_>,
        arguments: &Arguments<'_>,
    ) -> Lower<Option<Value>> {
        let types = self.cx.given(arguments.span);
        let member = Member { args: &types, ..method };
        let Some(method) = self.cx.static_function((of.class, from), member, arguments.span)? else {
            return Ok(None);
        };
        let args = self.args(arguments, method.callable.rest, method.callable.own_params())?;
        self.call_static_function(of, &method, args, arguments.span).map(Some)
    }

    /// A static method of the class `from` as a value: a closure whose code calls it, with the environment of its class.
    /// One that is not `bound` to the class `of` has no receiver, so it throws if it uses `this`.
    pub fn static_method_value(
        &mut self,
        (of, from): (ClassRef, ClassId),
        name: &str,
        bound: bool,
        span: Span,
    ) -> Lower<Value> {
        let given = self.cx.given(span);
        let method = Member { args: &given, ..Member::method(name) };
        let Some(method) = self.cx.static_function((of.class, from), method, span)? else {
            return self.fail(span, format!("the static member `{name}`"));
        };
        let member = Member::method(name);
        let throws = !bound && self.cx.static_owner(from, member).is_some_and(|c| self.cx.uses_static_this(c, member));
        let environment = self.ancestor(of, method.takes, span)?.environment;
        let Callable { name, signature, types, rest, .. } = method.callable;
        let params = signature.params[signature.params.len() - types.len()..].to_vec();
        let signature = rtc_ir::Signature::new(params, signature.ret).with_rest(rest);
        let suffix = if bound { "@bound" } else { "@value" };
        self.closure_of(format!("{name}.{suffix}"), (signature.clone(), environment), span, |f, params| {
            if throws {
                f.no_receiver();
                return Ok(());
            }
            let args = f.env.filter(|_| environment.is_some()).into_iter().chain(params.iter().copied()).collect();
            let value = f.call_op(Op::Call { function: name, args }, signature.ret);
            f.return_value(value, span)
        })
    }
}
