//! Classes: the struct and the vtable of their objects, and the signatures of their constructors, methods
//! and accessors, functions whose first parameter is `this`.

use rtc_analysis::called::{chosen, is_of_another, method_arguments};
use rtc_analysis::model::{ClassId, FunctionId, FunctionKind, MethodInfo, key_name};
use rtc_analysis::mono::{extended, given, given_each, outer};
use rtc_analysis::subst::Env;
use rtc_ir::{Shape, Signature, Slot, Type, Vtable};
use rtc_swc::ast::{Class, Expr};
use rtc_swc::common::Span;
use rtc_types::intern::{Parameter, Property, Signature as Checked, TypeId, well_known};

use crate::context::{Lower, ModuleCx};
use crate::instances::{ClassInstance, ClassKey};
use crate::ssa::index;

/// A method or an accessor: its name, its kind and, for a generic method, the type arguments of the call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Member<'n> {
    pub name: &'n str,
    pub kind: FunctionKind,
    pub args: &'n [TypeId],
    /// The signature it is called through.
    pub called: Option<&'n Checked>,
    /// Whether the last value it is called with is the array of a rest parameter.
    pub rest: bool,
}

impl<'n> Member<'n> {
    pub fn method(name: &'n str) -> Self {
        Self { name, kind: FunctionKind::Method, args: &[], called: None, rest: false }
    }

    pub fn getter(name: &'n str) -> Self {
        Self { name, kind: FunctionKind::Getter, args: &[], called: None, rest: false }
    }

    pub fn setter(name: &'n str) -> Self {
        Self { name, kind: FunctionKind::Setter, args: &[], called: None, rest: false }
    }

    fn is(&self, method: &MethodInfo) -> bool {
        method.name == self.name && method.kind == self.kind
    }
}

/// A function of a class.
#[derive(Clone, Debug)]
pub(crate) struct Callable {
    pub name: String,
    /// Its signature, with `this` first unless it is static, and then the environment of a class declared in a function
    /// for a constructor or a static member.
    pub signature: Signature,
    /// The checker's types of its parameters.
    pub types: Vec<TypeId>,
    /// Whether the last one is a rest parameter.
    pub rest: bool,
    /// Whether its code runs: nothing calls it otherwise.
    pub is_live: bool,
    /// Its signature in the program, the one that answers for all when it has overloads; none for an accessor.
    pub call: Option<Checked>,
}

impl Callable {
    /// The types of its own parameters, without `this` and the environment of its class.
    pub fn own_params(&self) -> &[Type] {
        &self.signature.params[self.signature.params.len() - self.types.len()..]
    }
}

/// A member in a vtable, with the class that declares it first.
pub(crate) type SlotMember = (ClassKey, String, FunctionKind);

/// The name of the field of the objects of `class`, declared in a function, that holds the environment of the class.
pub(crate) fn environment_field(class: ClassId) -> String {
    format!("{}{class}", rtc_analysis::shapes::CLASS_FIELD)
}

impl<'a> ModuleCx<'a> {
    pub fn instance(&self, key: ClassKey) -> &'a ClassInstance {
        &self.shared.instances.classes[key]
    }

    /// The declaration of `class`; every class that runs has one.
    pub fn class_ast(&self, class: ClassId) -> Option<&'a Class> {
        self.shared.model.classes[class].as_ref().map(|info| info.ast)
    }

    /// Whether `class` is declared in a function or a block, which makes another class each time it runs.
    pub fn is_local_class(&self, class: ClassId) -> bool {
        self.shared.model.classes[class].as_ref().is_some_and(|info| info.is_local)
    }

    fn own_member(&self, class: ClassId, member: Member<'_>, is_static: bool) -> Option<&'a MethodInfo> {
        let methods = self.shared.model.classes[class].iter().flat_map(|info| &info.methods);
        methods.filter(|m| m.is_static == is_static).find(|m| member.is(m))
    }

    /// The class that gives the objects of `key`, or `key` itself, the member `member`: the class or its nearest
    /// ancestor.
    pub fn owner(&self, key: ClassKey, member: Member<'_>) -> Option<ClassKey> {
        let mut line = self.shared.instances.line(key);
        line.find(|k| self.own_member(self.instance(*k).class, member, false).is_some())
    }

    /// The class that gives `class` the static member `member`.
    pub fn static_owner(&self, class: ClassId, member: Member<'_>) -> Option<ClassId> {
        let ancestry = self.shared.model.ancestry(class);
        ancestry.iter().copied().find(|c| self.own_member(*c, member, true).is_some())
    }

    /// Declares a function of `class` when another module has it.
    pub fn outside(&mut self, class: ClassId, callable: Callable) -> Callable {
        if callable.is_live && self.program().classes[class].file != self.file {
            self.declare(&callable.name, callable.signature.clone());
        }
        callable
    }

    /// Whether the method `member` of the objects of `key` has no place for the type arguments of its call, which are of
    /// another instantiation of the class.
    pub fn takes_other_keys(&self, key: ClassKey, member: Member<'_>) -> bool {
        let Some(owner) = self.owner(key, member) else { return false };
        let ClassInstance { class, env, .. } = self.instance(owner);
        let types = &mut *self.shared.types.borrow_mut();
        is_of_another(self.shared.model, types, (*class, member.name, env), (member.args, member.called))
    }

    /// The member `member` that the class `key` declares itself.
    pub fn member(&mut self, key: ClassKey, member: Member<'_>, span: Span) -> Lower<Callable> {
        let is_plain = member.args.is_empty() && member.called.is_none() && self.open_types.is_empty();
        let asked = is_plain.then(|| (key, member.name.to_owned(), member.kind));
        if let Some(known) = asked.as_ref().and_then(|asked| self.members.get(asked)).cloned() {
            // A class that could not be made fails again.
            self.class_type(key, span)?;
            return Ok(known);
        }
        let ClassInstance { class, env, .. } = self.instance(key);
        let property = self.properties(&[self.instance_type(key)], member.name).into_iter().next();
        let this = self.class_type(key, span)?;
        let mut callable = self.member_of(*class, member, (false, env), property, span)?;
        callable.signature.params.insert(0, this);
        let callable = self.outside(*class, callable);
        if let Some(asked) = asked {
            self.members.insert(asked, callable.clone());
        }
        Ok(callable)
    }

    /// The static member `member` that `class` declares itself.
    pub fn static_member(&mut self, class: ClassId, member: Member<'_>, span: Span) -> Lower<Callable> {
        let property = self.program().classes[class].statics.iter().find(|p| p.name == member.name).cloned();
        let env = self.class_scope(class);
        let mut callable = self.member_of(class, member, (true, &env), property, span)?;
        if self.is_local_class(class) {
            callable.signature.params.insert(0, Type::Ptr);
        }
        Ok(self.outside(class, callable))
    }

    /// The type arguments given at `span`, with those in force.
    pub fn given(&self, span: Span) -> Vec<TypeId> {
        given(self.shared.model, &mut self.shared.types.borrow_mut(), (self.file, span), &self.env)
    }

    /// The type arguments of each function that the call at `span` may call.
    pub fn given_each(&self, span: Span) -> Vec<Vec<TypeId>> {
        given_each(self.shared.model, &mut self.shared.types.borrow_mut(), (self.file, span), &self.env)
    }

    /// The signature that the call at `span` of `callee` goes through, with its type arguments.
    pub fn chosen(&self, callee: &Expr, span: Span) -> Option<Checked> {
        let types = &mut self.shared.types.borrow_mut();
        chosen(self.shared.model, types, (self.file, callee, span), &self.env)
    }

    /// The class `class` with the type arguments given at `span`; none when the program makes no object of it.
    pub fn key_at(&self, class: ClassId, span: Span) -> Option<ClassKey> {
        let names = self.shared.model.classes[class].as_ref().map_or(&[][..], |info| info.type_params.as_slice());
        let env = extended(self.class_scope(class), names, &self.given(span));
        self.shared.instances.key(class, &env)
    }

    /// Whether the checker's type `value` is that of a generic class, without its type arguments.
    pub fn is_generic_class(&self, value: TypeId) -> bool {
        self.program().classes.iter().any(|class| class.value == value && !class.construct.type_params.is_empty())
    }

    /// The type arguments in force around the declaration of `class`, seen from the code being lowered.
    pub fn class_scope(&self, class: ClassId) -> Env {
        let parent = self.shared.model.classes[class].as_ref().map(|info| info.parent);
        outer(self.shared.model, parent, &self.env)
    }

    /// The member `member` of `class` with the type arguments `env`, whose type `property` has.
    fn member_of(
        &mut self,
        class: ClassId,
        member: Member<'_>,
        (is_static, env): (bool, &Env),
        property: Option<Property>,
        span: Span,
    ) -> Lower<Callable> {
        let Some(property) = property else { return self.fail(span, format!("the member `{}`", member.name)) };
        let function = self.own_member(class, member, is_static).and_then(|method| method.function);
        let names = function.map_or(&[][..], |id| self.shared.model.functions[id].type_params.as_slice());
        let shared = self.shared;
        let arguments = |id| {
            let types = &mut *shared.types.borrow_mut();
            method_arguments(shared.model, types, (id, env), (member.args, member.called))
        };
        let own = function.map(arguments);
        let env = extended(env.clone(), names, &own.unwrap_or_default());
        let ty = self.without_receiver(self.instantiated(property.ty, &env, function));
        let (signature, types, rest) = match member.kind {
            FunctionKind::Getter => (Signature::new(Vec::new(), self.value_type(ty, span)?), Vec::new(), false),
            FunctionKind::Setter => (Signature::new(vec![self.value_type(ty, span)?], Type::Void), vec![ty], false),
            _ => (self.signature_of(ty, span)?, self.parameter_types(ty), self.has_rest(ty)),
        };
        let name = function.and_then(|id| self.shared.instances.name_of(id, &env));
        let is_live = name.is_some();
        let name = name.unwrap_or_default().to_owned();
        let call = if member.kind == FunctionKind::Method { self.call_of(ty) } else { None };
        Ok(Callable { name, signature, types, rest, is_live, call })
    }

    /// The signature `construct` of a class with the type arguments `env`, as the one of a function that gives nothing.
    pub fn constructing(&self, construct: &Checked, env: &Env) -> Checked {
        let of_class = |param: &Parameter| Parameter { ty: self.concrete_in(param.ty, env), ..param.clone() };
        let params: Vec<_> = construct.params.iter().map(of_class).collect();
        Checked::new(self.taken(&params), well_known::VOID)
    }

    /// The function that gives its fields to a new object of the class `key`.
    pub fn constructor(&mut self, key: ClassKey, span: Span) -> Lower<Callable> {
        let ClassInstance { class, env, .. } = self.instance(key);
        let function: Option<FunctionId> = self.shared.model.classes[*class].as_ref().map(|info| info.constructor);
        let declared = &self.program().classes[*class];
        let overloads: Vec<_> = declared.overloads.iter().map(|call| self.constructing(call, env)).collect();
        let construct =
            if overloads.is_empty() { self.constructing(&declared.construct, env) } else { self.joined(&overloads) };
        let mut signature = self.signature(&construct, span)?;
        if self.is_local_class(*class) {
            signature.params.insert(0, Type::Ptr);
        }
        signature.params.insert(0, self.class_type(key, span)?);
        let types = construct.params.iter().map(|p| p.ty).collect();
        let rest = construct.params.last().is_some_and(|p| p.rest);
        let name = function.and_then(|id| self.shared.instances.name_of(id, env));
        let is_live = name.is_some();
        let name = name.unwrap_or_default().to_owned();
        Ok(self.outside(*class, Callable { name, signature, types, rest, is_live, call: Some(construct) }))
    }

    /// The struct of the objects of the class `key`, with its superclass and its vtable.
    pub fn class_type(&mut self, key: ClassKey, span: Span) -> Lower<Type> {
        if let Some(shape) = self.class_shapes.get(&key) {
            return Ok(Type::Struct(*shape));
        }
        let ClassInstance { class, base, shape, .. } = self.instance(key);
        if base.is_none() && self.class_ast(*class).is_some_and(|ast| ast.super_class.is_some()) {
            return self.fail(span, "a class that extends this value");
        }
        let extends = match base {
            Some(base) => {
                self.class_type(*base, span)?;
                Some(self.class_shapes[base])
            }
            None => None,
        };
        let mut fields = self.fields(*shape, span)?;
        if let Some(base) = extends {
            // A field declared again with a narrower type is the field of the superclass.
            let inherited = self.out.shapes[base as usize].fields.clone();
            if !fields.iter().map(|f| &f.name).take(inherited.len()).eq(inherited.iter().map(|f| &f.name)) {
                return self.fail(span, "a class whose fields do not follow those of its superclass");
            }
            fields.splice(..inherited.len(), inherited);
        }
        let id = index(self.out.shapes.len());
        let declared = &self.program().classes[*class];
        let name = if self.program().declares_errors(declared.file) {
            // The runtime makes objects of these classes, with a type id of its own for each.
            format!("@error.{}", declared.name)
        } else {
            self.shapes().names[*shape].clone()
        };
        self.out.shapes.push(Shape { name, extends, vtable: None, fields });
        self.class_shapes.insert(key, id);
        if self.shapes().shapes[*shape].layout.vtable {
            let slots = self.slots(key, span);
            if slots.is_err() {
                // A class without its vtable is none: what asks for it again gets the same failure.
                self.class_shapes.remove(&key);
            }
            let vtable =
                Vtable { extends: extends.and_then(|base| self.out.shapes[base as usize].vtable), slots: slots? };
            self.out.vtables.push(vtable);
            self.out.shapes[id as usize].vtable = Some(index(self.out.vtables.len() - 1));
        }
        Ok(Type::Struct(id))
    }

    /// The checker's type of the objects of the class `key`.
    pub fn instance_type(&self, key: ClassKey) -> TypeId {
        let ClassInstance { class, env, .. } = self.instance(key);
        self.concrete_in(self.program().classes[*class].instance, env)
    }

    /// The class whose objects have the type `ty`.
    pub fn class_of(&self, ty: &Type) -> Option<ClassKey> {
        let Type::Struct(shape) = ty else { return None };
        self.class_shapes.iter().find(|(_, s)| *s == shape).map(|(key, _)| *key)
    }

    /// The members in the vtable of the class `key`, those of its ancestors first. A generic method has none: the code
    /// asks the object for its class.
    pub fn slot_members(&self, key: ClassKey) -> Vec<SlotMember> {
        let mut out: Vec<SlotMember> = Vec::new();
        for ancestor in self.shared.instances.ancestry(key).into_iter().rev() {
            let info = self.shared.model.classes[self.instance(ancestor).class].as_ref();
            let methods = info.into_iter().flat_map(|info| &info.methods);
            for method in methods.filter(|m| !m.is_static && !m.name.starts_with('#') && !self.is_generic(m)) {
                if !out.iter().any(|(_, name, kind)| *name == method.name && *kind == method.kind) {
                    out.push((ancestor, method.name.clone(), method.kind));
                }
            }
        }
        out
    }

    fn is_generic(&self, method: &MethodInfo) -> bool {
        method.function.is_some_and(|id| !self.shared.model.functions[id].type_params.is_empty())
    }

    fn slots(&mut self, key: ClassKey, span: Span) -> Lower<Vec<Slot>> {
        let members = self.slot_members(key);
        let member = |name, kind| Member { name, kind, args: &[], called: None, rest: false };
        members.iter().map(|(first, name, kind)| self.slot(key, *first, member(name, *kind), span)).collect()
    }

    /// The slot of `member`, which `first` is the first to declare, in the vtable of the class `key`. Its signature is
    /// the one `first` gives it, which a call through that class uses.
    pub fn slot(&mut self, key: ClassKey, first: ClassKey, member: Member<'_>, span: Span) -> Lower<Slot> {
        let owner = self.owner(key, member).unwrap_or(first);
        let mut signature = self.member(first, member, span)?.signature;
        signature.params[0] = self.class_type(owner, span)?;
        let own = self.member(owner, member, span)?;
        let function = if !own.is_live {
            None
        } else if own.signature == signature {
            Some(own.name)
        } else {
            let name = self.bridge_name(&own.name, first);
            let signature = signature.clone();
            let bridge = Callable { name, signature, types: Vec::new(), rest: false, is_live: true, call: None };
            Some(self.outside(self.instance(owner).class, bridge).name)
        };
        let kind = match member.kind {
            FunctionKind::Getter => "@get.",
            FunctionKind::Setter => "@set.",
            _ => "",
        };
        Ok(Slot { name: format!("{kind}{}", member.name), signature, function })
    }

    /// The name of the function that gives the method `method` the signature of the class `first`.
    pub fn bridge_name(&self, method: &str, first: ClassKey) -> String {
        let name = &self.instance(first).name;
        format!("{method}.@as.{}", name.rsplit_once('#').map_or(name.as_str(), |(_, name)| name))
    }

    /// The name a member of `class` is declared with; none for a key computed when the program runs.
    pub fn key_name(&self, class: ClassId, key: &rtc_swc::ast::PropName) -> Option<String> {
        key_name(self.shared.model, self.program().classes[class].file, key)
    }
}
