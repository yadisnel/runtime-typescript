//! Classes (009 FR-009): the struct and the vtable of their instances, their constructors, methods and accessors as
//! functions whose first parameter is `this`, and their statics as globals of the module.

use rtc_analysis::collect::{constructor_param, field_name, instance_initializer};
use rtc_analysis::layout::Absence;
use rtc_analysis::model::{ClassId, FunctionKind, Param, key_name};
use rtc_ir::{Op, Shape, Signature, Slot, Type, Value, Vtable};
use rtc_swc::ast::{Class, ClassMember, Constructor, Expr, NewExpr, Pat};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Type as Checked, TypeId};
use rtc_types::ir::SymbolId;

use crate::calls::Arguments;
use crate::context::{FunctionCx, Lower, ModuleCx, Receiver, Scope};
use crate::functions::{Source, emit};
use crate::ssa::index;

/// A method or an accessor: its name and its kind.
pub(crate) type Member<'n> = (&'n str, FunctionKind);

/// A function of a class.
pub(crate) struct Callable {
    pub name: String,
    /// Its signature, with `this` first unless it is static.
    pub signature: Signature,
    /// The checker's types of its parameters.
    types: Vec<TypeId>,
    /// Whether the last one is a rest parameter.
    pub rest: bool,
}

/// The constructor `class` writes.
fn written_constructor(class: &Class) -> Option<&Constructor> {
    class.body.iter().find_map(|m| match m {
        ClassMember::Constructor(c) if c.body.is_some() => Some(c),
        _ => None,
    })
}

impl ModuleCx<'_> {
    /// The class that gives the instances of `class`, or `class` itself, the member `name`: the class or its nearest
    /// ancestor.
    pub fn owner(&self, class: ClassId, (name, kind): Member<'_>, is_static: bool) -> Option<ClassId> {
        let own = |c: &ClassId| {
            let methods = self.shared.model.classes[*c].iter().flat_map(|info| &info.methods);
            methods.filter(|m| m.is_static == is_static).any(|m| m.name == name && m.kind == kind)
        };
        self.shared.model.ancestry(class).into_iter().find(own)
    }

    fn class_name(&self, class: ClassId) -> String {
        let info = &self.program().classes[class];
        let module = self.program().module(info.file).map_or("", |m| m.name.as_str());
        format!("{module}#{}", info.name)
    }

    fn member_name(&self, class: ClassId, (name, kind): Member<'_>, is_static: bool) -> String {
        let kind = match kind {
            FunctionKind::Getter => "@get.",
            FunctionKind::Setter => "@set.",
            _ => "",
        };
        let place = if is_static { "@static." } else { "" };
        format!("{}.{place}{kind}{name}", self.class_name(class))
    }

    /// Declares a function of `class` when another module has it.
    fn callable(&mut self, class: ClassId, callable: Callable) -> Callable {
        if self.program().classes[class].file != self.file {
            self.declare(&callable.name, callable.signature.clone());
        }
        callable
    }

    /// The member `member` that `class` declares itself.
    pub fn member(&mut self, class: ClassId, member: Member<'_>, is_static: bool, span: Span) -> Lower<Callable> {
        let shared = self.shared;
        let info = &self.program().classes[class];
        let statics = info.statics.iter().find(|p| p.name == member.0).cloned();
        let of_instance = || shared.objects.properties(&[info.instance], member.0).into_iter().next();
        let Some(property) = (if is_static { statics } else { of_instance() }) else {
            return self.fail(span, format!("the member `{}`", member.0));
        };
        let (mut signature, types, rest) = match member.1 {
            FunctionKind::Getter => {
                (Signature { params: Vec::new(), ret: self.value_type(property.ty, span)? }, Vec::new(), false)
            }
            FunctionKind::Setter => {
                let params = vec![self.value_type(property.ty, span)?];
                (Signature { params, ret: Type::Void }, vec![property.ty], false)
            }
            _ => {
                let signature = self.signature_of(property.ty, span)?;
                (signature, self.parameter_types(property.ty), self.has_rest(property.ty))
            }
        };
        if !is_static {
            signature.params.insert(0, self.class_type(class, span)?);
        }
        let name = self.member_name(class, member, is_static);
        Ok(self.callable(class, Callable { name, signature, types, rest }))
    }

    /// The function that gives its fields to a new instance of `class`.
    fn constructor(&mut self, class: ClassId, span: Span) -> Lower<Callable> {
        let construct = &self.program().classes[class].construct;
        let mut signature = self.signature(construct, span)?;
        signature.params.insert(0, self.class_type(class, span)?);
        signature.ret = Type::Void;
        let types = construct.params.iter().map(|p| p.ty).collect();
        let rest = construct.params.last().is_some_and(|p| p.rest);
        let name = format!("{}.@constructor", self.class_name(class));
        Ok(self.callable(class, Callable { name, signature, types, rest }))
    }

    /// The struct of the instances of `class`, with its superclass and its vtable.
    pub fn class_type(&mut self, class: ClassId, span: Span) -> Lower<Type> {
        if let Some(shape) = self.class_shapes.get(&class) {
            return Ok(Type::Struct(*shape));
        }
        let shared = self.shared;
        let Some(shape) = shared.objects.class_shape(class) else { return self.fail(span, "a generic class") };
        let base = self.program().classes[class].base;
        let ast = shared.model.classes[class].as_ref().map(|info| info.ast);
        if base.is_none() && ast.is_some_and(|ast| ast.super_class.is_some()) {
            return self.fail(span, "a class that extends this value");
        }
        let extends = match base {
            Some(base) => {
                self.class_type(base, span)?;
                Some(self.class_shapes[&base])
            }
            None => None,
        };
        let mut fields = self.fields(shape, &[], span)?;
        if let Some(base) = extends {
            // A field declared again with a narrower type is the field of the superclass.
            let inherited = self.out.shapes[base as usize].fields.clone();
            if !fields.iter().map(|f| &f.name).take(inherited.len()).eq(inherited.iter().map(|f| &f.name)) {
                return self.fail(span, "a class whose fields do not follow those of its superclass");
            }
            fields.splice(..inherited.len(), inherited);
        }
        let id = index(self.out.shapes.len());
        self.out.shapes.push(Shape { name: format!("@object.{shape}"), extends, vtable: None, fields });
        self.class_shapes.insert(class, id);
        if shared.objects.has_vtable(shape) {
            let vtable = Vtable {
                extends: extends.and_then(|base| self.out.shapes[base as usize].vtable),
                slots: self.slots(class, span)?,
            };
            self.out.vtables.push(vtable);
            self.out.shapes[id as usize].vtable = Some(index(self.out.vtables.len() - 1));
        }
        Ok(Type::Struct(id))
    }

    /// The class whose instances have the type `ty`.
    pub fn class_of(&self, ty: &Type) -> Option<ClassId> {
        let Type::Struct(shape) = ty else { return None };
        self.class_shapes.iter().find(|(_, s)| *s == shape).map(|(class, _)| *class)
    }

    /// The members in the vtable of `class`, those of its ancestors first, each with the class that declares it first.
    pub fn slot_members(&self, class: ClassId) -> Vec<(ClassId, String, FunctionKind)> {
        let mut out: Vec<(ClassId, String, FunctionKind)> = Vec::new();
        for ancestor in self.shared.model.ancestry(class).into_iter().rev() {
            let methods = self.shared.model.classes[ancestor].iter().flat_map(|info| &info.methods);
            for method in methods.filter(|m| !m.is_static && !m.name.starts_with('#')) {
                if !out.iter().any(|(_, name, kind)| *name == method.name && *kind == method.kind) {
                    out.push((ancestor, method.name.clone(), method.kind));
                }
            }
        }
        out
    }

    fn slots(&mut self, class: ClassId, span: Span) -> Lower<Vec<Slot>> {
        let members = self.slot_members(class);
        members.iter().map(|(first, name, kind)| self.slot(class, *first, (name, *kind), span)).collect()
    }

    /// The slot of `member`, which `first` is the first to declare, in the vtable of `class`. Its signature is the one
    /// `first` gives it, which a call through that class uses.
    fn slot(&mut self, class: ClassId, first: ClassId, member: Member<'_>, span: Span) -> Lower<Slot> {
        let owner = self.owner(class, member, false).unwrap_or(first);
        let mut signature = self.member(first, member, false, span)?.signature;
        signature.params[0] = self.class_type(owner, span)?;
        let has_code = {
            let methods = self.shared.model.classes[owner].iter().flat_map(|info| &info.methods);
            methods.filter(|m| !m.is_static).any(|m| (m.name.as_str(), m.kind) == member && m.function.is_some())
        };
        let function = if has_code {
            let own = self.member(owner, member, false, span)?;
            Some(if own.signature == signature {
                own.name
            } else {
                let name = self.bridge_name(owner, first, member);
                self.callable(owner, Callable { name, signature: signature.clone(), types: Vec::new(), rest: false })
                    .name
            })
        } else {
            None
        };
        let kind = match member.1 {
            FunctionKind::Getter => "@get.",
            FunctionKind::Setter => "@set.",
            _ => "",
        };
        Ok(Slot { name: format!("{kind}{}", member.0), signature, function })
    }

    fn bridge_name(&self, owner: ClassId, first: ClassId, member: Member<'_>) -> String {
        format!("{}.@as.{}", self.member_name(owner, member, false), self.program().classes[first].name)
    }

    /// Lowers the functions of `class`, a class of the module.
    pub fn class_functions(&mut self, class: ClassId) {
        let Some(info) = &self.shared.model.classes[class] else { return };
        let span = info.ast.span;
        let constructor = self.constructor_function(class, info.ast);
        self.unsupported.extend(constructor.err());
        for member in &info.ast.body {
            let (name, function, kind, is_static) = match member {
                ClassMember::Method(m) => {
                    (key_name(self.shared.model, info.file, &m.key), &m.function, m.kind, m.is_static)
                }
                ClassMember::PrivateMethod(m) => (Some(format!("#{}", m.key.name)), &m.function, m.kind, m.is_static),
                _ => continue,
            };
            let Some(source) = Source::function(function) else { continue };
            let done = match name {
                Some(name) => self.method((class, is_static), (&name, kind_of(kind)), &source),
                None => self.fail(member.span(), "a computed key"),
            };
            self.unsupported.extend(done.err());
        }
        if self.shared.objects.class_shape(class).is_some_and(|shape| self.shared.objects.has_vtable(shape)) {
            for (first, name, kind) in self.slot_members(class) {
                let done = self.bridge(class, first, (&name, kind), span);
                self.unsupported.extend(done.err());
            }
        }
    }

    fn method(&mut self, (class, is_static): (ClassId, bool), member: Member<'_>, source: &Source<'_>) -> Lower<()> {
        self.runs_through(source)?;
        let callable = self.member(class, member, is_static, source.span)?;
        let types = callable.types;
        let own = usize::from(!is_static);
        emit(self, callable.name, source.span, &callable.signature, None, |f, params| {
            f.scope = Some(Scope { class, is_static });
            f.this = params[..own].first().map(|this| Receiver::Value(*this));
            f.code(source, &params[own..], &types)
        })
    }

    /// The function that fills the slot of a method of `class` whose signature is not the one of the slot: it converts
    /// the arguments and the result.
    fn bridge(&mut self, class: ClassId, first: ClassId, member: Member<'_>, span: Span) -> Lower<()> {
        if self.owner(class, member, false) != Some(class) {
            return Ok(());
        }
        let slot = self.slot(class, first, member, span)?;
        let name = self.bridge_name(class, first, member);
        if slot.function.as_ref() != Some(&name) {
            return Ok(());
        }
        let own = self.member(class, member, false, span)?;
        emit(self, name, span, &slot.signature, None, |f, params| {
            let args = f.passed(params, &own.signature.params, span)?;
            let value = f.call_op(Op::Call { function: own.name, args }, own.signature.ret);
            f.return_value(value, span)
        })
    }

    fn constructor_function(&mut self, class: ClassId, ast: &Class) -> Lower<()> {
        let callable = self.constructor(class, ast.span)?;
        let types = callable.types;
        let base = self.program().classes[class].base;
        emit(self, callable.name, ast.span, &callable.signature, None, |f, params| {
            f.scope = Some(Scope { class, is_static: false });
            f.this = Some(Receiver::Value(params[0]));
            let Some(written) = written_constructor(ast) else {
                if let Some(base) = base {
                    let parent = f.cx.constructor(base, ast.span)?;
                    let args = f.passed(&params[1..], &parent.signature.params[1..], ast.span)?;
                    f.construct(params[0], parent, args);
                }
                f.initialize(class)?;
                return f.end_of_code(ast.span);
            };
            for ((param, value), ty) in written.params.iter().map(constructor_param).zip(&params[1..]).zip(&types) {
                let pat = match param {
                    Param::Pattern(pat) => pat.clone(),
                    Param::Field(binding) => Pat::Ident(binding.clone()),
                    Param::FieldDefault(assign) => Pat::Assign(assign.clone()),
                };
                f.parameter(&pat, *value, *ty)?;
            }
            if base.is_none() {
                f.initialize(class)?;
            }
            f.block(written.body.as_ref().map_or(&[], |body| &body.stmts))?;
            f.end_of_code(ast.span)
        })
    }
}

fn kind_of(kind: rtc_swc::ast::MethodKind) -> FunctionKind {
    match kind {
        rtc_swc::ast::MethodKind::Method => FunctionKind::Method,
        rtc_swc::ast::MethodKind::Getter => FunctionKind::Getter,
        rtc_swc::ast::MethodKind::Setter => FunctionKind::Setter,
    }
}

impl FunctionCx<'_, '_> {
    /// The instance the function runs on, seen as one of its class.
    pub fn this_object(&mut self) -> Option<Value> {
        match self.this? {
            Receiver::Value(value) => Some(value),
            Receiver::Captured(field) => Some(self.captured(field)),
        }
    }

    /// The class `expr` stands for: its name, or `this` in a static member.
    pub fn class_value(&mut self, expr: &Expr) -> Option<ClassId> {
        match crate::exprs::bare(expr) {
            Expr::This(_) => self.scope.filter(|s| s.is_static).map(|s| s.class),
            expr => {
                let symbol = self.cx.named(expr)?;
                let class = self.cx.shared.classes.get(&symbol).copied()?;
                self.check_class(class, symbol);
                Some(class)
            }
        }
    }

    /// Throws `ERR_TDZ` when the declaration of `class` did not run. The code of the class sees its own binding, which
    /// has a value before the statics run.
    fn check_class(&mut self, class: ClassId, symbol: SymbolId) {
        if !self.cx.shared.late.contains(&symbol) || self.scope.is_some_and(|s| s.class == class) {
            return;
        }
        let ready = self.class_flag(symbol);
        let ready = self.body.emit(Op::LoadGlobal(ready), Type::I1);
        self.check_ready(ready, symbol);
    }

    fn class_flag(&mut self, symbol: SymbolId) -> u32 {
        let external = self.cx.program().symbols[symbol].file != self.cx.file;
        let name = format!("{}.@ready", self.cx.global_name(symbol));
        self.cx.global(name, Type::I1, external)
    }

    /// Runs the declaration of `class`: its static fields and blocks, in order.
    pub fn define_class(&mut self, class: ClassId, symbol: SymbolId) -> Lower<()> {
        let Some(info) = &self.cx.shared.model.classes[class] else { return Ok(()) };
        let outer = self.scope.replace(Scope { class, is_static: true });
        for member in &info.ast.body {
            let (name, value) = match member {
                ClassMember::ClassProp(p) if p.is_static && !p.declare => {
                    (key_name(self.cx.shared.model, info.file, &p.key), &p.value)
                }
                ClassMember::PrivateProp(p) if p.is_static => (Some(format!("#{}", p.key.name)), &p.value),
                ClassMember::StaticBlock(block) => {
                    self.block(&block.body.stmts)?;
                    continue;
                }
                _ => continue,
            };
            let Some(name) = name else { return self.fail(member.span(), "a computed key") };
            let (global, ty) = self.static_field(class, &name, member.span())?;
            let value = match value {
                Some(value) => self.expr(value)?,
                None if self.cx.members(&ty).contains(&Type::Undefined) => self.undefined(),
                None => continue,
            };
            let value = self.fitted(value, &ty, member.span())?;
            self.body.effect(Op::StoreGlobal { global, value });
        }
        self.scope = outer;
        if self.cx.shared.late.contains(&symbol) {
            let (global, value) = (self.class_flag(symbol), self.boolean(true));
            self.body.effect(Op::StoreGlobal { global, value });
        }
        Ok(())
    }

    /// The class that declares the static field `name` of `class`, itself or an ancestor.
    fn static_owner(&self, class: ClassId, name: &str) -> Option<ClassId> {
        let model = self.cx.shared.model;
        model.ancestry(class).into_iter().find(|c| {
            let info = model.classes[*c].as_ref();
            info.is_some_and(|info| {
                info.ast.body.iter().any(|m| match m {
                    ClassMember::ClassProp(p) if p.is_static => {
                        key_name(model, info.file, &p.key).as_deref() == Some(name)
                    }
                    ClassMember::PrivateProp(p) => p.is_static && name.strip_prefix('#') == Some(&*p.key.name),
                    _ => false,
                })
            })
        })
    }

    /// The global of the static field `name` that `class` declares, and its type.
    fn static_field(&mut self, class: ClassId, name: &str, span: Span) -> Lower<(u32, Type)> {
        let info = &self.cx.program().classes[class];
        let Some(property) = info.statics.iter().find(|p| p.name == name) else {
            return self.fail(span, format!("the static member `{name}`"));
        };
        let mut ty = self.cx.value_type(property.ty, span)?;
        if property.optional {
            ty = self.cx.union(&[ty, Type::Undefined]);
        }
        let external = info.file != self.cx.file;
        let name = format!("{}.@static.{name}", self.cx.class_name(class));
        Ok((self.cx.global(name, ty.clone(), external), ty))
    }

    pub fn read_static(&mut self, class: ClassId, name: &str, span: Span) -> Lower<Value> {
        if let Some(owner) = self.static_owner(class, name) {
            let (global, ty) = self.static_field(owner, name, span)?;
            return Ok(self.body.emit(Op::LoadGlobal(global), ty));
        }
        let member = (name, FunctionKind::Getter);
        let Some(owner) = self.cx.owner(class, member, true) else {
            return self.fail(span, "a method as a value");
        };
        let getter = self.cx.member(owner, member, true, span)?;
        Ok(self.call_op(Op::Call { function: getter.name, args: Vec::new() }, getter.signature.ret))
    }

    pub fn write_static(&mut self, class: ClassId, name: &str, value: Value, span: Span) -> Lower<()> {
        if let Some(owner) = self.static_owner(class, name) {
            if owner != class {
                // JavaScript gives the subclass a property of its own.
                return self.fail(span, "a write of a static field through a subclass");
            }
            let (global, ty) = self.static_field(owner, name, span)?;
            let value = self.fitted(value, &ty, span)?;
            self.body.effect(Op::StoreGlobal { global, value });
            return Ok(());
        }
        let member = (name, FunctionKind::Setter);
        let Some(owner) = self.cx.owner(class, member, true) else {
            return self.fail(span, format!("the static member `{name}`"));
        };
        let setter = self.cx.member(owner, member, true, span)?;
        let args = self.passed(&[value], &setter.signature.params, span)?;
        self.call_op(Op::Call { function: setter.name, args }, Type::Void);
        Ok(())
    }

    /// The call of the static method `name` of `class`; none when it is not a method.
    pub fn call_static(&mut self, class: ClassId, name: &str, arguments: &Arguments<'_>) -> Lower<Option<Value>> {
        let member = (name, FunctionKind::Method);
        let Some(owner) = self.cx.owner(class, member, true) else { return Ok(None) };
        let method = self.cx.member(owner, member, true, arguments.span)?;
        let args = self.args(arguments, method.rest, &method.signature.params)?;
        Ok(Some(self.call_op(Op::Call { function: method.name, args }, method.signature.ret)))
    }

    /// `new C(…)`.
    pub fn new_object(&mut self, new: &NewExpr) -> Lower<Value> {
        let Some(class) = self.class_value(&new.callee) else {
            return self.fail(new.span, "a `new` of this value");
        };
        let ty = self.cx.class_type(class, new.span)?;
        let object = self.alloc(ty);
        let shared = self.cx.shared;
        let absences = shared.objects.class_shape(class).map_or_else(Vec::new, |shape| shared.objects.absences(shape));
        self.start_fields(object, &absences, |absence| absence != Absence::Bit, new.span)?;
        let constructor = self.cx.constructor(class, new.span)?;
        let arguments = Arguments { args: new.args.as_deref().unwrap_or_default(), span: new.span };
        let args = self.args(&arguments, constructor.rest, &constructor.signature.params[1..])?;
        self.construct(object, constructor, args);
        Ok(self.cast(object, &Type::Ptr))
    }

    /// Runs `constructor` on `object`.
    fn construct(&mut self, object: Value, constructor: Callable, args: Vec<Value>) {
        let this = self.cast(object, &constructor.signature.params[0]);
        let args = [this].into_iter().chain(args).collect();
        self.call_op(Op::Call { function: constructor.name, args }, Type::Void);
    }

    /// `super(…)`, after which the fields of the class get their values.
    pub fn super_constructor(&mut self, arguments: &Arguments<'_>) -> Lower<Value> {
        let class = self.scope.map(|s| s.class);
        let base = class.and_then(|class| self.cx.program().classes[class].base);
        let (Some(class), Some(base)) = (class, base) else {
            return self.fail(arguments.span, "`super` of this class");
        };
        let parent = self.cx.constructor(base, arguments.span)?;
        let args = self.args(arguments, parent.rest, &parent.signature.params[1..])?;
        let Some(this) = self.this_object() else { return self.fail(arguments.span, "`super` here") };
        self.construct(this, parent, args);
        self.initialize(class)?;
        Ok(self.undefined())
    }

    /// Gives the fields of `class` the values of their initializers, and of the parameters that declare them.
    fn initialize(&mut self, class: ClassId) -> Lower<()> {
        let Some(info) = &self.cx.shared.model.classes[class] else { return Ok(()) };
        let instance = [self.cx.program().classes[class].instance];
        for member in &info.ast.body {
            let Some(initializer) = instance_initializer(member) else { continue };
            let name = match member {
                ClassMember::ClassProp(p) => key_name(self.cx.shared.model, info.file, &p.key),
                ClassMember::PrivateProp(p) => Some(format!("#{}", p.key.name)),
                _ => None,
            };
            let Some(name) = name else { return self.fail(member.span(), "this field of a class") };
            let value = self.expr(initializer)?;
            let Some(this) = self.this_object() else { return self.fail(member.span(), "`this` here") };
            self.write_property(this, &instance, &name, value, member.span())?;
        }
        let params = written_constructor(info.ast).into_iter().flat_map(|c| &c.params).map(constructor_param);
        for param in params {
            let Some(binding) = field_name(&param) else { continue };
            let symbol = self.cx.declared(&binding.id)?;
            let value = self.read(symbol, binding.id.span)?;
            let Some(this) = self.this_object() else { return self.fail(binding.id.span, "`this` here") };
            self.write_property(this, &instance, &binding.id.sym, value, binding.id.span)?;
        }
        Ok(())
    }

    /// `value instanceof C`.
    pub fn instance_of(&mut self, value: Value, class: &Expr) -> Lower<Value> {
        let Some(id) = self.class_value(class) else {
            return self.fail(class.span(), "an `instanceof` of this value");
        };
        let Type::Struct(shape) = self.cx.class_type(id, class.span())? else { return Ok(value) };
        let ty = self.ty(value);
        if let Type::Union(_) = ty {
            return self.per_member(value, &Type::I1, |f, inner, member| Ok(Some(f.is_instance(inner, member, shape))));
        }
        Ok(self.is_instance(value, &ty, shape))
    }

    fn is_instance(&mut self, value: Value, ty: &Type, shape: u32) -> Value {
        match ty {
            Type::Ptr => self.body.emit(Op::InstanceOf { value, shape }, Type::I1),
            _ => self.boolean(false),
        }
    }

    /// The class whose members `super` names here, and the instance.
    pub fn super_class(&self, span: Span) -> Lower<(ClassId, bool)> {
        let scope = self.scope.and_then(|s| Some((self.cx.program().classes[s.class].base?, s.is_static)));
        scope.map_or_else(|| self.fail(span, "`super` here"), Ok)
    }
}

/// Whether the checker's type `ty` has a signature to call.
pub(crate) fn callable(types: &rtc_types::intern::Interner, ty: TypeId) -> Option<TypeId> {
    let calls = |id: &TypeId| matches!(types.get(*id), Checked::Object { calls, .. } if !calls.is_empty());
    types.members(ty).into_iter().find(calls)
}
