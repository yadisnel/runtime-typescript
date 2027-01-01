//! Devirtualization: what each call calls. A method call is direct when the class of its receiver is
//! known, by the type or by the flow, or when every class the receiver may be has the same implementation.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use rtc_swc::ast::Expr;
use rtc_types::intern::{Property, Type, TypeId};

use crate::compat::{Admits, admits, may_be_library};
use crate::model::{ClassId, FunctionId, FunctionKind, Model, Named, Node, callee_member, peel};
use crate::reach::Reach;
use crate::uses::{CallSite, Uses};

/// How many type parameters may extend one another.
const HOPS: usize = 16;

/// What a call calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// This function.
    Direct(FunctionId),
    /// The method in this slot of the vtable of the receiver, one of these.
    Virtual {
        /// The slot, among the methods of the class tree in declaration order.
        slot: usize,
        /// The methods it may be.
        methods: Vec<FunctionId>,
    },
    /// The method of the receiver's class, told by its type id: the classes have no superclass with the method.
    ByClass(Vec<(ClassId, FunctionId)>),
    /// A function value.
    Value,
    /// A method of a class, a function value the object holds under the same name, or native code when the object is
    /// one of the library: the type id tells.
    Mixed(Vec<FunctionId>),
    /// Native code.
    Native,
}

/// Why a call has its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Why {
    /// It names the function.
    Named,
    /// It is a static member, `super`, or a constructor.
    Fixed,
    /// The receiver is made by a `new` of the class.
    KnownClass,
    /// One implementation is all the program has for the receiver's type.
    OneImplementation,
    /// The classes the receiver may be implement it differently.
    Overridden,
    /// The object, or a variable, holds the function.
    Held,
    /// The program does not declare it.
    Library,
    /// The value of a computed key tells which member it is.
    Keyed,
    /// The receiver may be an object of the library, whose types are structural too.
    MaybeLibrary,
}

/// The decision taken for a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    /// What it calls.
    pub target: Target,
    /// Why.
    pub why: Why,
}

/// The targets of the calls of a program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Targets {
    /// The decision of each call, by its node.
    pub calls: BTreeMap<Node, Decision>,
    /// The methods each called member may be, and the getters that may give what it calls, by the node of the member.
    pub members: BTreeMap<Node, Vec<FunctionId>>,
}

/// The targets of the calls `reach` found.
#[must_use]
pub fn devirtualize(model: &Model<'_>, reach: &Reach) -> Targets {
    let mut resolver =
        Resolver { model, reach, literals: Vec::new(), admitted: HashMap::new(), having: HashMap::new() };
    let mut sources: Vec<(usize, &Uses<'_>)> =
        reach.functions.iter().map(|id| (model.functions[*id].node.file, &model.uses[*id])).collect();
    let bindings = model.binding_uses.iter().filter(|(symbol, _)| reach.bindings.contains(symbol));
    sources.extend(bindings.map(|(symbol, uses)| (model.program.symbols[*symbol].file, uses)));
    for (file, literal) in
        sources.iter().flat_map(|(_, u)| u.objects.iter().map(|(file, literal, _)| (*file, *literal)))
    {
        let types = &model.program.types;
        let ty = model.program.type_of(file, literal);
        resolver.literals.extend(ty.map(|ty| types.declared_properties(ty)));
    }
    let mut targets = Targets::default();
    for id in &reach.functions {
        for call in &model.uses[*id].calls {
            resolver.call(*id, call, &mut targets);
        }
    }
    for (symbol, uses) in &model.binding_uses {
        if reach.bindings.contains(symbol) {
            let module = model.modules[&model.program.symbols[*symbol].file];
            uses.calls.iter().for_each(|call| resolver.call(module, call, &mut targets));
        }
    }
    targets
}

/// A class with the function of its member of some name.
type Member = (ClassId, FunctionId);

struct Resolver<'m, 'p> {
    model: &'m Model<'p>,
    reach: &'m Reach,
    /// The properties of the object literals that are made.
    literals: Vec<Vec<Property>>,
    admitted: HashMap<TypeId, Admits>,
    /// The classes with instances that have a member of each name and kind asked about, with that member.
    having: HashMap<(String, FunctionKind), Rc<[Member]>>,
}

impl Resolver<'_, '_> {
    fn call(&mut self, id: FunctionId, call: &CallSite<'_>, targets: &mut Targets) {
        let decision = self.decide(id, call, targets);
        targets.calls.insert(call.node, decision);
    }

    fn decide(&mut self, id: FunctionId, call: &CallSite<'_>, targets: &mut Targets) -> Decision {
        let file = self.model.functions[id].node.file;
        let fixed = |function: Option<FunctionId>| match function {
            Some(function) => Decision { target: Target::Direct(function), why: Why::Fixed },
            None => Decision { target: Target::Native, why: Why::Library },
        };
        let Some(callee) = call.callee() else {
            let base = self.model.class_around(id).and_then(|c| self.model.classes[c].as_ref()?.base);
            let constructor = base.and_then(|b| self.model.classes[b].as_ref()).map(|b| b.constructor);
            return fixed(constructor.filter(|_| call.is_super()));
        };
        match self.model.named(file, callee) {
            Some(Named::Function(function)) => {
                return Decision { target: Target::Direct(function), why: Why::Named };
            }
            Some(Named::Class(class)) => {
                return fixed(self.model.classes[class].as_ref().map(|c| c.constructor));
            }
            Some(Named::Native(_) | Named::Namespace(_)) => {
                return Decision { target: Target::Native, why: Why::Library };
            }
            _ => {}
        }
        if let Expr::SuperProp(property) = peel(callee) {
            let base = self.model.class_around(id).and_then(|c| self.model.classes[c].as_ref()?.base);
            let name = self.model.super_name(file, &property.prop);
            let method = base.zip(name).and_then(|(b, n)| self.model.method(b, &n, FunctionKind::Method, false));
            return fixed(method.and_then(|m| m.function));
        }
        match callee_member(callee) {
            Some(member) => {
                let decision = self.member(id, file, member);
                let methods = decision.target.functions();
                let getters = self.getters(id, file, member);
                let reached = methods.iter().copied().chain(getters).collect();
                targets.members.insert(Node::new(file, member.span), reached);
                let kinds = self.model.program.kinds_at(file, call.span());
                if kinds.is_empty() {
                    return decision;
                }
                let of_kinds =
                    kinds.iter().filter_map(|kind| kind.symbol.and_then(|symbol| self.model.function_of(symbol)));
                let why = if methods.is_empty() { Why::Library } else { Why::MaybeLibrary };
                let functions: BTreeSet<FunctionId> = methods.into_iter().chain(of_kinds).collect();
                Decision { target: Target::Mixed(functions.into_iter().collect()), why }
            }
            None => Decision { target: Target::Value, why: Why::Held },
        }
    }

    /// The decision for the call of `member`: the one of its name, or all the functions of the names its key may be.
    fn member(&mut self, id: FunctionId, file: usize, member: &rtc_swc::ast::MemberExpr) -> Decision {
        let names = self.model.member_names(file, &member.prop);
        let mut decisions: Vec<Decision> = Vec::new();
        for name in &names {
            let decision = self.named_member(id, file, member, name);
            // No library type has a method named by a number: it is an element of an array or a tuple.
            let is_element = decision.target == Target::Native && name.parse::<f64>().is_ok();
            decisions.push(if is_element { Decision { target: Target::Value, why: Why::Held } } else { decision });
        }
        match decisions.len() {
            0 => Decision { target: Target::Value, why: Why::Held },
            1 => decisions.remove(0),
            _ => {
                let functions: BTreeSet<FunctionId> = decisions.iter().flat_map(|d| d.target.functions()).collect();
                Decision { target: Target::Mixed(functions.into_iter().collect()), why: Why::Keyed }
            }
        }
    }

    fn named_member(&mut self, id: FunctionId, file: usize, member: &rtc_swc::ast::MemberExpr, name: &str) -> Decision {
        if let Some(named) = self.model.named(file, &member.obj)
            && let Named::Class(class) = named
        {
            let method = self.model.method(class, name, FunctionKind::Method, true).and_then(|m| m.function);
            return match method {
                Some(function) => Decision { target: Target::Direct(function), why: Why::Fixed },
                None => Decision { target: Target::Value, why: Why::Held },
            };
        }
        if let Some(class) = self.known_class(file, &member.obj) {
            let method = self.model.method(class, name, FunctionKind::Method, false).and_then(|m| m.function);
            let is_field = self.model.properties_of(class).iter().any(|p| p.name == name);
            return match method {
                Some(function) => Decision { target: Target::Direct(function), why: Why::KnownClass },
                None if is_field => Decision { target: Target::Value, why: Why::Held },
                None => Decision { target: Target::Native, why: Why::Library },
            };
        }
        let ty = self.model.program.type_of(file, &member.obj);
        if let Some(decision) = ty.and_then(|ty| self.static_member(ty, name)) {
            return decision;
        }
        let own = matches!(peel(&member.obj), Expr::This(_)).then(|| self.model.class_around(id)).flatten();
        let found = self.implementations(ty, own, name, FunctionKind::Method);
        let held = own.is_none() && self.is_held(ty, name);
        let types = &self.model.program.types;
        let library = own.is_none() && ty.is_none_or(|ty| may_be_library(types, ty));
        self.choose(name, found, held, library)
    }

    /// The getters that may give the function that a call of `member` runs: `box.opened()`, where `opened` gives one.
    fn getters(&mut self, id: FunctionId, file: usize, member: &rtc_swc::ast::MemberExpr) -> BTreeSet<FunctionId> {
        let ty = self.model.program.type_of(file, &member.obj);
        let own = matches!(peel(&member.obj), Expr::This(_)).then(|| self.model.class_around(id)).flatten();
        let mut out = BTreeSet::new();
        for name in self.model.member_names(file, &member.prop) {
            let of_class = ty.map(|ty| self.of_class(ty, &name, FunctionKind::Getter)).unwrap_or_default();
            out.extend(of_class.into_iter().filter_map(|(_, function)| function));
            out.extend(self.implementations(ty, own, &name, FunctionKind::Getter).into_iter().map(|(_, f)| f));
        }
        out
    }

    /// The static `name` of kind `kind` in each class that `ty` may be, one that extends another included; empty when
    /// `ty` is not a class.
    fn of_class(&self, ty: TypeId, name: &str, kind: FunctionKind) -> Vec<(ClassId, Option<FunctionId>)> {
        let Some(of) = self.held_class(ty) else { return Vec::new() };
        let extending = self.reach.classes.iter().filter(|c| self.model.ancestry(**c).contains(&of));
        extending.map(|c| (*c, self.model.method(*c, name, kind, true).and_then(|m| m.function))).collect()
    }

    /// The class that a value of type `ty` is, with its type arguments or without them.
    fn held_class(&self, ty: TypeId) -> Option<ClassId> {
        let program = self.model.program;
        program.class_held(&program.types, self.bound(ty))
    }

    /// What the type parameter `ty` extends, or `ty` when it is none.
    fn bound(&self, ty: TypeId) -> TypeId {
        let types = &self.model.program.types;
        let of = |ty: &TypeId| if let Type::Param(param) = types.get(*ty) { types.constraint(*param) } else { None };
        std::iter::successors(Some(ty), of).take(HOPS).last().unwrap_or(ty)
    }

    /// The decision for the static `name` of a value that is a class: `this` in a static member, or a class a variable
    /// holds. The class is the one of the type or one that extends it; none when `ty` is not a class.
    fn static_member(&self, ty: TypeId, name: &str) -> Option<Decision> {
        self.held_class(ty)?;
        let mut held = false;
        let mut found = Vec::new();
        for (class, method) in self.of_class(ty, name, FunctionKind::Method) {
            match method {
                Some(function) => found.push((class, function)),
                None => held = true,
            }
        }
        let functions: BTreeSet<FunctionId> = found.iter().map(|(_, f)| *f).collect();
        let first = functions.first().copied();
        Some(match first {
            None => Decision { target: Target::Value, why: Why::Held },
            Some(_) if held => Decision { target: Target::Mixed(functions.into_iter().collect()), why: Why::Held },
            Some(one) if functions.len() == 1 => Decision { target: Target::Direct(one), why: Why::OneImplementation },
            Some(_) => Decision { target: Target::ByClass(found), why: Why::Overridden },
        })
    }

    /// The class of an object made by a `new` here, or held for ever by a variable made with one.
    fn known_class(&self, file: usize, object: &Expr) -> Option<ClassId> {
        match peel(object) {
            Expr::New(new) => match self.model.named(file, &new.callee)? {
                Named::Class(class) => Some(class),
                _ => None,
            },
            Expr::Ident(ident) => {
                let symbol = self.model.symbol(file, ident)?;
                self.model.made_with(symbol)
            }
            _ => None,
        }
    }

    /// The classes a value of type `ty` may be, with the member `name` of kind `kind` of each; for `this`, those of
    /// `own` and the classes that extend it.
    fn implementations(
        &mut self,
        ty: Option<TypeId>,
        own: Option<ClassId>,
        name: &str,
        kind: FunctionKind,
    ) -> Vec<(ClassId, FunctionId)> {
        let mut having = self.having(name, kind).to_vec();
        having.retain(|(class, _)| match own {
            Some(own) => self.model.ancestry(*class).contains(&own),
            None => ty.is_none_or(|ty| self.model.admits_instance(ty, *class)),
        });
        having
    }

    /// The classes with instances that have the member `name` of kind `kind`, each with its own.
    fn having(&mut self, name: &str, kind: FunctionKind) -> Rc<[Member]> {
        let (model, reach) = (self.model, self.reach);
        let of = |class: &ClassId| Some((*class, model.method(*class, name, kind, false)?.function?));
        let find = || reach.instantiated.iter().filter_map(of).collect();
        Rc::clone(self.having.entry((name.to_owned(), kind)).or_insert_with(find))
    }

    /// Whether an object literal, or a field of a class, of type `ty` may hold a function under `name`.
    fn is_held(&mut self, ty: Option<TypeId>, name: &str) -> bool {
        let types = &self.model.program.types;
        let mut admitted = |object: &[Property]| {
            ty.is_none_or(|ty| self.admitted.entry(ty).or_insert_with(|| admits(types, ty)).object(types, object))
        };
        let has = |object: &[Property]| object.iter().any(|p| p.name == name);
        if self.literals.iter().any(|literal| has(literal) && admitted(literal)) {
            return true;
        }
        let model = self.model;
        self.reach.instantiated.iter().any(|class| {
            has(model.properties_of(*class))
                && model.method(*class, name, FunctionKind::Method, false).is_none()
                && ty.is_none_or(|ty| model.admits_instance(ty, *class))
        })
    }

    fn choose(&self, name: &str, found: Vec<(ClassId, FunctionId)>, held: bool, library: bool) -> Decision {
        let methods: Vec<FunctionId> = found.iter().map(|(_, f)| *f).collect::<BTreeSet<_>>().into_iter().collect();
        match (methods.as_slice(), held) {
            ([], false) if library => Decision { target: Target::Native, why: Why::Library },
            (_, false) if library => Decision { target: Target::Mixed(methods), why: Why::MaybeLibrary },
            ([], true) if !library => Decision { target: Target::Value, why: Why::Held },
            ([], false) => Decision { target: Target::Native, why: Why::Library },
            (_, true) => Decision { target: Target::Mixed(methods), why: Why::Held },
            ([one], false) => Decision { target: Target::Direct(*one), why: Why::OneImplementation },
            (_, false) => {
                let target = match self.slot(name, &found) {
                    Some(slot) => Target::Virtual { slot, methods },
                    None => Target::ByClass(found),
                };
                Decision { target, why: Why::Overridden }
            }
        }
    }

    /// The slot of `name` in the vtables of the classes of `found`, when an ancestor of all of them declares it.
    fn slot(&self, name: &str, found: &[(ClassId, FunctionId)]) -> Option<usize> {
        let mut common = self.model.ancestry(found.first()?.0).to_vec();
        for (class, _) in found {
            let ancestry = self.model.ancestry(*class);
            common.retain(|c| ancestry.contains(c));
        }
        let owner = common.into_iter().find(|c| self.model.method(*c, name, FunctionKind::Method, false).is_some())?;
        vtable(self.model, owner).iter().position(|(n, kind)| n == name && *kind == FunctionKind::Method)
    }
}

impl Target {
    /// The functions of the program it may call by itself; those of a value are not known here.
    #[must_use]
    pub fn functions(&self) -> Vec<FunctionId> {
        match self {
            Target::Direct(function) => vec![*function],
            Target::Virtual { methods, .. } | Target::Mixed(methods) => methods.clone(),
            Target::ByClass(found) => found.iter().map(|(_, f)| *f).collect(),
            Target::Value | Target::Native => Vec::new(),
        }
    }
}

/// The methods and accessors with a slot in the vtable of `class`, by slot: those of its superclass first, in
/// declaration order. A private or static one has none.
#[must_use]
pub fn vtable(model: &Model<'_>, class: ClassId) -> Vec<(String, FunctionKind)> {
    let mut slots: Vec<(String, FunctionKind)> = Vec::new();
    for ancestor in model.ancestry(class).iter().rev() {
        let methods = model.classes[*ancestor].iter().flat_map(|c| &c.methods);
        for method in methods.filter(|m| !m.is_static && !m.name.starts_with('#')) {
            let slot = (method.name.clone(), method.kind);
            if !slots.contains(&slot) {
                slots.push(slot);
            }
        }
    }
    slots
}
