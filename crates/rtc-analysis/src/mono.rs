//! Monomorphization: one instantiation of each generic function per list of concrete type arguments the
//! program reaches, and the merging of those whose code is the same. The bodies are not copied: an [`Instance`] is a
//! function with the type arguments in force in it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Interner, Signature, Type, TypeId, well_known};
use rtc_types::ir::SymbolId;
use rtc_types::lang_kinds::KindCall;
use rtc_types::relate::Relations;

use crate::called::{chosen, function_arguments, held_arguments, is_of_another, key_owners, method_arguments};
use crate::compat::admits;
use crate::inspect::inspected;
use crate::model::{ClassId, FunctionId, FunctionKind, Model, Named, Node, callee_member, peel};
use crate::parallel::{Workers, in_parallel};
use crate::reach::Reach;
use crate::repr::Repr;
use crate::subst::{Env, apply, open, parts};
use crate::uses::{CallSite, MemberUse, MemberUseKind, NameUse};

/// How deep a type argument may nest (`strict::generic-depth`).
pub const MAX_DEPTH: usize = 64;

/// The index of an instantiation in [`Mono::instances`].
pub type InstanceId = usize;

/// A function with its type arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    /// The function.
    pub function: FunctionId,
    /// The type arguments in force in it: those of the generic code around it, of its class and its own.
    pub env: Env,
    /// The instantiation whose code serves it; itself when it has code of its own.
    pub merged_into: InstanceId,
    /// Whether the program gives it these type arguments. A generic function that is only a value has `unknown` for
    /// them, and so does the code inside it.
    pub is_asked: bool,
}

/// The instantiations of a program.
#[derive(Debug)]
pub struct Mono {
    /// The instantiations of every reached function; one that is not generic has one, without type arguments.
    pub instances: Vec<Instance>,
    /// The classes with instances, each with its type arguments, those they inherit from included.
    pub classes: Vec<(ClassId, Env)>,
    /// What each call of a function or a constructor by name calls, by the instantiation it is in.
    pub calls: BTreeMap<(InstanceId, Node), InstanceId>,
    /// The calls left out because a type argument nests deeper than [`MAX_DEPTH`].
    pub too_deep: BTreeSet<Node>,
    /// The program's types with the ones the instantiations make; the ids of the program's are the same.
    pub types: Interner,
}

/// The instantiations of what `reach` found. The result does not depend on `workers`.
#[must_use]
pub fn monomorphize(model: &Model<'_>, reach: &Reach, workers: &dyn Workers) -> Mono {
    let mut maker = Maker {
        model,
        reach,
        mono: Mono {
            instances: Vec::new(),
            classes: Vec::new(),
            calls: BTreeMap::new(),
            too_deep: BTreeSet::new(),
            types: model.program.types.clone(),
        },
        ids: HashMap::new(),
        edges: Vec::new(),
        guessed: Vec::new(),
        callers: Vec::new(),
        generic: generic_methods(model),
        methods: Vec::new(),
        seen: HashMap::new(),
        depths: HashMap::new(),
        reached: HashMap::new(),
    };
    if maker.is_adopted(THEN) {
        maker.methods.push(MethodCall {
            name: THEN.to_owned(),
            arguments: Vec::new(),
            called: None,
            receiver: Receiver::Unknown,
        });
    }
    for id in &reach.functions {
        if scope(model, *id).is_empty() {
            maker.instance(*id, Vec::new());
        }
    }
    maker.run();
    maker.mark_asked();
    merge(model, &mut maker.mono, &maker.edges, workers);
    maker.mono
}

/// The type arguments that code written inside `parent` sees of those in force in `env`, a function inside it.
#[must_use]
pub fn outer(model: &Model<'_>, parent: Option<FunctionId>, env: &Env) -> Env {
    let length = parent.map_or(0, |p| scope(model, p).len());
    env.iter().take(length).cloned().collect()
}

/// The type arguments `outer` with those of the type parameters `names`: `arguments`, and `unknown` for each one that
/// has none.
#[must_use]
pub fn extended(outer: Env, names: &[String], arguments: &[TypeId]) -> Env {
    let given = arguments.iter().copied().chain(std::iter::repeat(well_known::UNKNOWN));
    outer.into_iter().chain(names.iter().cloned().zip(given)).collect()
}

/// The type arguments given at `span` of `file`, in code where those of `env` are in force.
pub fn given(model: &Model<'_>, types: &mut Interner, (file, span): (usize, Span), env: &Env) -> Vec<TypeId> {
    let given = model.program.type_arguments_at(file, span).map(|a| a.arguments.clone()).unwrap_or_default();
    // `Box<string>` written and the type `new Box("")` makes are one type.
    let concrete = given.into_iter().map(|ty| {
        let ty = apply(types, ty, env);
        open(types, ty)
    });
    concrete.collect()
}

/// The type arguments of each function that the call at `span` in `file` may call, in code where those of `env` are in
/// force: one list for each array that its receiver may be, or the only one.
#[must_use]
pub fn given_each(model: &Model<'_>, types: &mut Interner, (file, span): (usize, Span), env: &Env) -> Vec<Vec<TypeId>> {
    let all = given(model, types, (file, span), env);
    let receivers = model.program.receivers_at(file, span);
    if receivers.is_empty() {
        return vec![all];
    }
    let mut lists: Vec<Vec<TypeId>> = Vec::new();
    for element in receivers {
        let element = apply(types, *element, env);
        let element = open(types, element);
        let list: Vec<TypeId> = [element].into_iter().chain(all.iter().skip(1).copied()).collect();
        // The last one stays the last: it may be the one of the objects that are no lists.
        lists.retain(|other| *other != list);
        lists.push(list);
    }
    lists
}

/// What the call at `span` in `file` runs for each kind of receiver of the library, in code where the type arguments of
/// `env` are in force.
#[must_use]
pub fn kinds(model: &Model<'_>, types: &mut Interner, (file, span): (usize, Span), env: &Env) -> Vec<KindCall> {
    let mut concrete = |ty: TypeId| {
        let ty = apply(types, ty, env);
        open(types, ty)
    };
    let calls = model.program.kinds_at(file, span).iter().map(|call| KindCall {
        receiver: concrete(call.receiver),
        symbol: call.symbol,
        arguments: call.arguments.iter().map(|ty| concrete(*ty)).collect(),
    });
    calls.collect()
}

/// The class that `class` with the type arguments `env` extends, with its own type arguments.
pub fn base(model: &Model<'_>, types: &mut Interner, class: ClassId, env: &Env) -> Option<(ClassId, Env)> {
    let info = model.classes[class].as_ref()?;
    let (base, parent) = (info.base?, info.ast.super_class.as_deref()?);
    let base_info = model.classes[base].as_ref()?;
    let arguments = given(model, types, (info.file, parent.span()), env);
    Some((base, extended(outer(model, Some(base_info.parent), env), &base_info.type_params, &arguments)))
}

/// The names of the type parameters in force in function `id`, outer ones first.
#[must_use]
pub fn scope(model: &Model<'_>, id: FunctionId) -> Vec<String> {
    let info = &model.functions[id];
    let class = info.class.filter(|_| !info.is_static).and_then(|c| model.classes[c].as_ref());
    let mut names = info.parent.map_or_else(Vec::new, |parent| scope(model, parent));
    names.extend(class.iter().flat_map(|c| c.type_params.iter().cloned()));
    names.extend(info.type_params.iter().cloned());
    names
}

/// The method of an object that is taken for a promise.
pub(crate) const THEN: &str = "then";

/// A call of a method that may be generic.
#[derive(Clone, PartialEq, Eq, Hash)]
struct MethodCall {
    name: String,
    /// Its type arguments; none when it is made through a type whose method is not generic.
    arguments: Vec<TypeId>,
    /// The signature it is made through, when it is known.
    called: Option<Signature>,
    receiver: Receiver,
}

/// The object a method is called on.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Receiver {
    Unknown,
    /// `this`, in code of this class.
    This(ClassId),
    /// A value of this type.
    Of(TypeId),
}

struct Maker<'m, 'p> {
    model: &'m Model<'p>,
    reach: &'m Reach,
    mono: Mono,
    ids: HashMap<(FunctionId, Env), InstanceId>,
    /// The instantiations each one calls or creates, in the order of its code.
    edges: Vec<Vec<InstanceId>>,
    /// Those of `edges`, by the one they come from, that go to a generic function without its type arguments.
    guessed: Vec<(InstanceId, InstanceId)>,
    /// The names of the generic methods of the program.
    generic: HashSet<String>,
    /// The calls of those names.
    methods: Vec<MethodCall>,
    /// The position of each one in `methods`.
    seen: HashMap<MethodCall, usize>,
    /// The instantiations that make each of `methods`, by its position there.
    callers: Vec<(InstanceId, usize)>,
    depths: HashMap<TypeId, usize>,
    /// Whether a call on a receiver may be made on an object with the methods of a class.
    reached: HashMap<(Receiver, ClassId), bool>,
}

impl Maker<'_, '_> {
    fn instance(&mut self, function: FunctionId, env: Env) -> InstanceId {
        let next = self.mono.instances.len();
        let id = *self.ids.entry((function, env.clone())).or_insert(next);
        if id == next {
            self.mono.instances.push(Instance { function, env, merged_into: id, is_asked: false });
            self.edges.push(Vec::new());
        }
        id
    }

    fn run(&mut self) {
        let (mut next, mut classes, mut methods) = (0, 0, 0);
        loop {
            while next < self.mono.instances.len() {
                self.body(next);
                next += 1;
            }
            // The methods of each class with instances, for the type arguments seen since the last round.
            let seen = (self.mono.classes.len(), self.methods.len());
            if (classes, methods) == seen {
                return;
            }
            self.class_methods();
            (classes, methods) = seen;
        }
    }

    /// The instantiations the code of `id` needs.
    fn body(&mut self, id: InstanceId) {
        let model = self.model;
        let Instance { function, env, .. } = self.mono.instances[id].clone();
        let file = model.functions[function].node.file;
        self.of_generator(id, function, &env);
        let own = std::iter::once(&model.uses[function]);
        // The initializers of the module's used bindings run with it.
        let is_module = model.functions[function].kind == FunctionKind::Module;
        let bindings = model.binding_uses.iter().filter(|(symbol, _)| {
            is_module && self.reach.bindings.contains(symbol) && model.program.symbols[**symbol].file == file
        });
        for uses in own.chain(bindings.map(|(_, uses)| uses)) {
            for call in &uses.calls {
                self.call(id, file, call, &env);
            }
            for (symbol, how) in &uses.names {
                if let Some(target) = model.function_of(*symbol)
                    && (matches!(how, NameUse::Value | NameUse::Object)
                        || (*how == NameUse::Called && !self.is_generic(target)))
                {
                    self.value(id, target, &env);
                }
            }
            self.named_values(id, file, &uses.values, &env);
            for member in uses.members.iter().filter(|member| member.kind == MemberUseKind::Read) {
                self.method_read(id, member, &env);
            }
            for literal in &uses.functions {
                if !model.has_name(*literal) || !self.is_generic(*literal) {
                    self.value(id, *literal, &env);
                }
            }
            for class in &uses.classes {
                if self.reach.instantiated.contains(class) {
                    self.class_value(*class, &env);
                }
            }
        }
    }

    /// The generic functions and classes that the code of `id` reads as values, with the type arguments that each place
    /// gives them.
    fn named_values(&mut self, id: InstanceId, file: usize, values: &[(SymbolId, Span)], env: &Env) {
        let model = self.model;
        for (symbol, span) in values {
            let class = model.class_of(*symbol);
            let function = model.function_of(*symbol).filter(|target| self.is_generic(*target));
            if class.is_none() && function.is_none() {
                continue;
            }
            let mut arguments = given(model, &mut self.mono.types, (file, *span), env);
            if arguments.is_empty() {
                let held = function.and_then(|target| {
                    let around = outer(model, model.functions[target].parent, env);
                    held_arguments(model, &mut self.mono.types, *symbol, &around)
                });
                let Some(held) = held else { continue };
                arguments = held;
            }
            if let Some(class) = class {
                let made = self.new_class(class, &arguments, env);
                self.edges[id].extend(made);
            } else if let Some(target) = function {
                let info = &model.functions[target];
                let around = outer(model, info.parent, env);
                let types = &mut self.mono.types;
                let arguments = function_arguments(model, types, (target, &around), (&arguments, None));
                let made = self.instance(target, extended(around, &info.type_params, &arguments));
                self.edges[id].push(made);
            }
        }
    }

    /// The functions of `std/lang/` that the code of `function`, a generator, calls.
    fn of_generator(&mut self, id: InstanceId, function: FunctionId, env: &Env) {
        let info = &self.model.functions[function];
        let Some(functions) = self.model.program.generators.filter(|_| info.is_generator) else { return };
        let made = if info.is_async { functions.made_async } else { functions.made };
        let given = given(self.model, &mut self.mono.types, (info.node.file, info.node.span()), env);
        for (symbol, count) in [(made, 3), (functions.yielded, 2), (functions.ended, 2)] {
            let Some(target) = self.model.function_of(symbol) else { continue };
            let names = &self.model.functions[target].type_params;
            let arguments = given.iter().take(count).copied().collect::<Vec<TypeId>>();
            let arguments =
                function_arguments(self.model, &mut self.mono.types, (target, &Env::new()), (&arguments, None));
            let target = self.instance(target, extended(Env::new(), names, &arguments));
            self.edges[id].push(target);
        }
    }

    fn is_generic(&self, function: FunctionId) -> bool {
        !self.model.functions[function].type_params.is_empty()
    }

    /// Whether the methods `name` are called where an object of the program with a `then` is taken for a promise.
    fn is_adopted(&self, name: &str) -> bool {
        name == THEN && self.model.program.thenables.is_some()
    }

    /// A function used as a value: its own type parameters, which no call gives, take any value.
    fn value(&mut self, from: InstanceId, function: FunctionId, env: &Env) {
        if !self.reach.functions.contains(&function) {
            return;
        }
        let info = &self.model.functions[function];
        let around = outer(self.model, info.parent, env);
        let arguments = function_arguments(self.model, &mut self.mono.types, (function, &around), (&[], None));
        let to = extended(around, &info.type_params, &arguments);
        let target = self.instance(function, to);
        self.edges[from].push(target);
        if !info.type_params.is_empty() {
            self.guessed.push((from, target));
        }
    }

    /// Marks the instantiations whose type arguments the program gives: those without an `unknown`, and those that one
    /// of them needs with an `unknown` it does write.
    fn mark_asked(&mut self) {
        let mut pending: Vec<InstanceId> = Vec::new();
        let has_thenables = self.is_adopted(THEN);
        for (id, instance) in self.mono.instances.iter_mut().enumerate() {
            let info = &self.model.functions[instance.function];
            let is_adopted = has_thenables && info.name == THEN && info.class.is_some();
            instance.is_asked = is_adopted || instance.env.iter().all(|(_, ty)| *ty != well_known::UNKNOWN);
            pending.extend(instance.is_asked.then_some(id));
        }
        let mut asked = self.edges.clone();
        for (from, to) in &self.guessed {
            let at = asked[*from].iter().position(|target| target == to);
            at.map(|at| asked[*from].swap_remove(at));
        }
        for (from, method) in &self.callers {
            asked[*from].extend(self.statics_called(&self.methods[*method]));
        }
        while let Some(from) = pending.pop() {
            let mut needed = std::mem::take(&mut asked[from]);
            needed.extend(self.members_with(from));
            for to in needed {
                if !std::mem::replace(&mut self.mono.instances[to].is_asked, true) {
                    pending.push(to);
                }
            }
        }
    }

    /// The instantiations of the static methods of one name with the type arguments a call gives; those of an object
    /// come with its constructor.
    fn statics_called(&self, MethodCall { name, arguments, .. }: &MethodCall) -> Vec<InstanceId> {
        let is_called = |instance: &Instance| {
            let of = &self.model.functions[instance.function];
            let own = instance.env.iter().rev().zip(arguments.iter().rev());
            of.is_static
                && of.name == *name
                && of.type_params.len() == arguments.len()
                && own.into_iter().all(|((_, ty), given)| ty == given)
        };
        let instances = self.mono.instances.iter().enumerate();
        instances.filter(|(_, instance)| is_called(instance)).map(|(id, _)| id).collect()
    }

    /// The instantiations an object needs when `constructor` is of one: the methods of its class with the same type
    /// arguments, and the constructor of its superclass.
    fn members_with(&mut self, constructor: InstanceId) -> Vec<InstanceId> {
        let Instance { function, env, .. } = self.mono.instances[constructor].clone();
        let info = &self.model.functions[function];
        let Some(class) = info.class.filter(|_| info.kind == FunctionKind::Constructor) else { return Vec::new() };
        let base = base(self.model, &mut self.mono.types, class, &env);
        let is_member = |instance: &Instance| {
            let of = &self.model.functions[instance.function];
            of.class == Some(class) && !of.is_static && instance.env.starts_with(&env)
        };
        let instances = self.mono.instances.iter().enumerate();
        let members = instances.filter(|(_, instance)| is_member(instance)).map(|(id, _)| id);
        let base = base.and_then(|(base, env)| {
            let constructor = self.model.classes[base].as_ref()?.constructor;
            self.ids.get(&(constructor, env)).copied()
        });
        members.chain(base).collect()
    }

    /// A class made where it is declared without type arguments: one a value holds, or one that is not generic.
    fn class_value(&mut self, class: ClassId, env: &Env) {
        let Some(info) = &self.model.classes[class] else { return };
        let to = outer(self.model, Some(info.parent), env);
        if info.type_params.is_empty() {
            self.class(class, &to);
        } else if !self.model.class_has_name(class) {
            self.class(class, &extended(to, &info.type_params, &[]));
        }
    }

    fn call(&mut self, from: InstanceId, file: usize, call: &CallSite<'_>, env: &Env) {
        let Some(callee) = call.callee() else { return };
        let span = call.span();
        let arguments = given(self.model, &mut self.mono.types, (file, span), env);
        if !self.is_shallow(call.node, &arguments) {
            return;
        }
        let targets = match self.model.named(file, callee) {
            Some(Named::Function(function)) if self.is_generic(function) => {
                let info = &self.model.functions[function];
                let lists = given_each(self.model, &mut self.mono.types, (file, span), env);
                let around = outer(self.model, info.parent, env);
                let through = chosen(self.model, &mut self.mono.types, (file, callee, span), env);
                let mut made = Vec::new();
                for list in lists {
                    let types = &mut self.mono.types;
                    let list = function_arguments(self.model, types, (function, &around), (&list, through.as_ref()));
                    made.push(self.instance(function, extended(around.clone(), &info.type_params, &list)));
                }
                made
            }
            Some(Named::Class(class)) => Vec::from_iter(self.new_class(class, &arguments, env)),
            _ => {
                self.method_call((from, file, callee, span), &arguments, env);
                self.kind_calls(from, (file, span), env);
                Vec::new()
            }
        };
        for target in targets {
            self.edges[from].push(target);
            self.mono.calls.insert((from, call.node), target);
        }
    }

    /// The generic functions that the call at `span` runs for each kind of receiver.
    fn kind_calls(&mut self, from: InstanceId, (file, span): (usize, Span), env: &Env) {
        for call in kinds(self.model, &mut self.mono.types, (file, span), env) {
            let function = call.symbol.and_then(|symbol| self.model.function_of(symbol));
            let Some(function) = function.filter(|f| self.is_generic(*f)) else { continue };
            let info = &self.model.functions[function];
            let around = outer(self.model, info.parent, env);
            let types = &mut self.mono.types;
            let arguments = function_arguments(self.model, types, (function, &around), (&call.arguments, None));
            let made = self.instance(function, extended(around, &info.type_params, &arguments));
            self.edges[from].push(made);
        }
    }

    /// Notes `member` as a call when it is a generic method read as a value with its type arguments: `o.pick<string>`.
    fn method_read(&mut self, from: InstanceId, member: &MemberUse, env: &Env) {
        if !self.generic.contains(&member.name) {
            return;
        }
        let place = (member.node.file, member.node.span());
        let arguments = given(self.model, &mut self.mono.types, place, env);
        if arguments.is_empty() || !self.is_shallow(member.node, &arguments) {
            return;
        }
        let around = self.model.class_around(self.mono.instances[from].function).filter(|_| member.on_this);
        let receiver = around.map(Receiver::This).or(member.receiver.map(Receiver::Of)).unwrap_or(Receiver::Unknown);
        self.note(from, MethodCall { name: member.name.clone(), arguments, called: None, receiver });
    }

    fn note(&mut self, from: InstanceId, call: MethodCall) {
        let at = *self.seen.entry(call.clone()).or_insert(self.methods.len());
        if at == self.methods.len() {
            self.methods.push(call);
        }
        self.callers.push((from, at));
    }

    /// Notes the call at `span` of `callee`, a member of an object, when a class of the program has a generic method it may be.
    fn method_call(
        &mut self,
        (from, file, callee, span): (InstanceId, usize, &rtc_swc::ast::Expr, Span),
        arguments: &[TypeId],
        env: &Env,
    ) {
        let mut names = self.called_members(file, callee);
        names.retain(|name| self.generic.contains(name));
        if names.is_empty() {
            return;
        }
        let through = chosen(self.model, &mut self.mono.types, (file, callee, span), env);
        let receiver = self.receiver(from, file, callee);
        for name in names {
            self.note(from, MethodCall { name, arguments: arguments.to_vec(), called: through.clone(), receiver });
        }
    }

    /// The object whose member `callee`, in the code of `from`, is.
    fn receiver(&self, from: InstanceId, file: usize, callee: &rtc_swc::ast::Expr) -> Receiver {
        let Some(member) = callee_member(callee) else { return Receiver::Unknown };
        let object = peel(&member.obj);
        if matches!(object, rtc_swc::ast::Expr::This(_)) {
            let around = self.model.class_around(self.mono.instances[from].function);
            return around.map_or(Receiver::Unknown, Receiver::This);
        }
        self.model.program.type_of(file, object).map_or(Receiver::Unknown, Receiver::Of)
    }

    /// Whether a call on `receiver` may be made on an object with the methods of `class`: one of it or of a class that
    /// extends it.
    fn reaches(&mut self, receiver: Receiver, class: ClassId) -> bool {
        let model = self.model;
        *self.reached.entry((receiver, class)).or_insert_with(|| match receiver {
            Receiver::Unknown => true,
            Receiver::This(own) => model.ancestry(class).contains(&own) || model.ancestry(own).contains(&class),
            Receiver::Of(receiver) => {
                let types = &model.program.types;
                let admitted = admits(types, receiver);
                let mut heirs = (0..model.classes.len()).filter(|heir| model.ancestry(*heir).contains(&class));
                heirs.any(|heir| admitted.object(types, model.properties_of(heir)))
            }
        })
    }

    /// Whether no type argument of `arguments`, those of the call at `node`, is too deep.
    fn is_shallow(&mut self, node: Node, arguments: &[TypeId]) -> bool {
        let shallow = arguments.iter().all(|ty| self.depth(*ty, &mut Vec::new()) <= MAX_DEPTH);
        if !shallow {
            self.mono.too_deep.insert(node);
        }
        shallow
    }

    /// How deep `ty` nests; a type met inside itself adds nothing.
    fn depth(&mut self, ty: TypeId, inside: &mut Vec<TypeId>) -> usize {
        if let Some(known) = self.depths.get(&ty) {
            return *known;
        }
        if inside.contains(&ty) || inside.len() > MAX_DEPTH {
            return inside.len().saturating_sub(MAX_DEPTH);
        }
        inside.push(ty);
        let mut deepest = 0;
        for part in parts(&self.mono.types, ty) {
            deepest = deepest.max(1 + self.depth(part, inside));
        }
        inside.pop();
        if inside.is_empty() {
            self.depths.insert(ty, deepest);
        }
        deepest
    }

    fn new_class(&mut self, class: ClassId, arguments: &[TypeId], env: &Env) -> Option<InstanceId> {
        let info = self.model.classes[class].as_ref()?;
        let to = extended(outer(self.model, Some(info.parent), env), &info.type_params, arguments);
        self.class(class, &to);
        Some(self.instance(info.constructor, to))
    }

    /// Adds `class` with the type arguments `env`, and the classes it inherits from with theirs.
    fn class(&mut self, class: ClassId, env: &Env) {
        let Some(info) = &self.model.classes[class] else { return };
        if self.mono.classes.contains(&(class, env.clone())) {
            return;
        }
        self.mono.classes.push((class, env.clone()));
        self.instance(info.constructor, env.clone());
        let Some((base, to)) = base(self.model, &mut self.mono.types, class, env) else { return };
        let Some(parent) = info.ast.super_class.as_deref() else { return };
        let arguments: Vec<TypeId> = to.iter().map(|(_, ty)| *ty).collect();
        if self.is_shallow(Node::new(info.file, parent.span()), &arguments) {
            self.class(base, &to);
        }
    }

    /// Instantiates the reached methods of every class, those with type parameters for each list given to a method
    /// of their name.
    fn class_methods(&mut self) {
        let model = self.model;
        for (class, env) in self.mono.classes.clone() {
            let Some(info) = &model.classes[class] else { continue };
            for method in &info.methods {
                if !method.is_static && !self.fits_receiver(class, &method.name, &env) {
                    continue;
                }
                let of = (!method.is_static).then_some(class);
                let env = if method.is_static { outer(model, Some(info.parent), &env) } else { env.clone() };
                self.method(method, of, env);
            }
        }
        for class in &self.reach.classes {
            let Some(info) = &model.classes[*class] else { continue };
            if scope(model, info.parent).is_empty() {
                info.methods.iter().filter(|m| m.is_static).for_each(|m| self.method(m, None, Vec::new()));
            }
        }
    }

    /// Whether an object of `class` with the type arguments `env` has the type that the `this` parameter of its method
    /// `name` declares. No call reaches the method of another one, whose code may have no sense.
    fn fits_receiver(&mut self, class: ClassId, name: &str, env: &Env) -> bool {
        let types = &mut self.mono.types;
        let instance = self.model.program.classes[class].instance;
        let method = self.model.properties_of(class).iter().find(|property| property.name == name);
        let Some(Type::Object { calls, .. }) = method.map(|method| types.get(method.ty)) else { return true };
        let wanted: Vec<TypeId> = calls.iter().filter_map(|call| call.this).collect();
        if wanted.is_empty() || wanted.len() < calls.len() {
            return true;
        }
        let object = apply(types, instance, env);
        // Nothing makes an object with a value of `never` in it.
        if types.declared_properties(object).iter().any(|property| property.ty == well_known::NEVER) {
            return false;
        }
        let mut relations = Relations::default();
        wanted.into_iter().any(|this| {
            let this = apply(types, this, env);
            relations.would_fit(types, object, this)
        })
    }

    /// The instantiations of `method`, one of the objects of the class `of` unless it is static.
    fn method(&mut self, method: &crate::model::MethodInfo, of: Option<ClassId>, env: Env) {
        let Some(function) = method.function.filter(|f| self.reach.functions.contains(f)) else { return };
        let own = &self.model.functions[function].type_params;
        if own.is_empty() {
            self.instance(function, env);
            return;
        }
        let mut calls = self.methods.iter().filter(|call| call.name == method.name).cloned().collect::<Vec<_>>();
        calls.retain(|call| of.is_none_or(|class| self.reaches(call.receiver, class)));
        let (model, types, mut made) = (self.model, &mut self.mono.types, Vec::<Env>::new());
        for MethodCall { arguments, called, .. } in calls {
            let call = (&*arguments, called.as_ref());
            if of.is_some_and(|class| is_of_another(model, types, (class, &method.name, &env), call)) {
                continue;
            }
            let arguments = method_arguments(model, types, (function, &env), call);
            let own = own.iter().cloned().zip(arguments);
            made.push(env.iter().cloned().chain(own).collect());
        }
        for env in made {
            self.instance(function, env);
        }
    }

    /// The names of the member that a call in `file` may call.
    fn called_members(&self, file: usize, callee: &rtc_swc::ast::Expr) -> Vec<String> {
        match peel(callee) {
            rtc_swc::ast::Expr::SuperProp(property) => {
                self.model.super_name(file, &property.prop).into_iter().collect()
            }
            _ => callee_member(callee).map_or_else(Vec::new, |member| self.model.member_names(file, &member.prop)),
        }
    }
}

/// The class whose constructor is `function`.
fn made_by(model: &Model<'_>, function: FunctionId) -> Option<ClassId> {
    let is_constructor =
        |class: &ClassId| model.classes[*class].as_ref().is_some_and(|info| info.constructor == function);
    (0..model.classes.len()).find(is_constructor)
}

/// The names of the generic methods of the classes of `model`.
fn generic_methods(model: &Model<'_>) -> HashSet<String> {
    let methods = model.classes.iter().flatten().flat_map(|class| &class.methods);
    let is_generic = |function: FunctionId| !model.functions[function].type_params.is_empty();
    methods.filter(|method| method.function.is_some_and(is_generic)).map(|method| method.name.clone()).collect()
}

/// The type parameters that the code of each function with type arguments looks into.
fn looked_into(
    model: &Model<'_>,
    instances: &[Instance],
    workers: &dyn Workers,
) -> HashMap<FunctionId, BTreeSet<String>> {
    let functions = instances.iter().filter(|instance| !instance.env.is_empty()).map(|instance| instance.function);
    let functions: Vec<FunctionId> = functions.collect::<BTreeSet<_>>().into_iter().collect();
    let looked = in_parallel(workers, functions.len(), |at| {
        // What makes the objects of a class is apart for each list of keys that their methods take.
        let keys = made_by(model, functions[at]).map(|class| key_owners(model, class));
        inspected(model, functions[at]).into_iter().chain(keys.unwrap_or_default()).collect()
    });
    functions.into_iter().zip(looked).collect()
}

/// What tells the code of one argument apart: its representation, and its type where the code looks into it.
type ArgumentKey = (Repr, Option<TypeId>);

/// Merges the instantiations whose code is the same: of one function, with arguments held the same way, not looked
/// into, that call merged instantiations. It starts from the coarsest classes and splits them until none has two
/// instantiations that call different classes.
fn merge(model: &Model<'_>, mono: &mut Mono, edges: &[Vec<InstanceId>], workers: &dyn Workers) {
    let looked = looked_into(model, &mono.instances, workers);
    let mut keys: HashMap<(FunctionId, Vec<ArgumentKey>), usize> = HashMap::new();
    let mut classes: Vec<usize> = Vec::with_capacity(mono.instances.len());
    let Mono { instances, types, .. } = mono;
    for instance in instances.iter() {
        let is_looked = |name: &String| looked.get(&instance.function).is_some_and(|names| names.contains(name));
        let arguments = instance.env.iter().map(|(name, ty)| (Repr::held(types, *ty), is_looked(name).then_some(*ty)));
        let next = keys.len();
        classes.push(*keys.entry((instance.function, arguments.collect())).or_insert(next));
    }
    let mut count = keys.len();
    loop {
        let mut split: HashMap<(usize, Vec<usize>), usize> = HashMap::new();
        let refined: Vec<usize> = (0..classes.len())
            .map(|id| {
                let next = split.len();
                *split.entry((classes[id], edges[id].iter().map(|e| classes[*e]).collect())).or_insert(next)
            })
            .collect();
        classes = refined;
        if split.len() == count {
            break;
        }
        count = split.len();
    }
    let mut first: HashMap<usize, InstanceId> = HashMap::new();
    for (id, instance) in mono.instances.iter_mut().enumerate() {
        instance.merged_into = *first.entry(classes[id]).or_insert(id);
    }
}
