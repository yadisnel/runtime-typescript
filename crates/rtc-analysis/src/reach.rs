//! Reachability (008 FR-010): the functions, classes and module bindings a program uses from its entry points. The
//! modules the entries import run their initialization; a function is reached when it is named or when the code that
//! writes it as a value runs; a method, when its class has instances and something uses a member it may be.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rtc_types::intern::{Type, TypeId};
use rtc_types::ir::SymbolId;

use crate::compat::{Admits, admits};
use crate::model::{ClassId, FunctionId, FunctionKind, MethodInfo, Model, Node};
use crate::uses::{MemberUse, MemberUseKind, NameUse, Uses};
use crate::validated::told_names;

/// The members that native code, a statement or an operator calls without naming them: the conversions to a string
/// and JSON, the iteration and promise protocols, the cursors of the collections of `std` (009
/// `contracts/cursors.md`), and those of the sources and sinks of streams and of listeners.
pub(crate) const IMPLICIT_MEMBERS: [&str; 20] = [
    "toString",
    LOCAL_TEXT,
    "valueOf",
    "toJSON",
    "next",
    "return",
    "throw",
    "first$",
    "after$",
    "value$",
    "then",
    "start",
    "pull",
    "cancel",
    "transform",
    "flush",
    "write",
    "close",
    "abort",
    "handleEvent",
];

/// The module of the functions that the compiler and the runtime have, and the one that reads a property of any name.
const PROPERTY_OF: (&str, &str) = ("rt:lang/native.ts", "propertyOf");
/// The one that calls the member [`LOCAL_TEXT`] of any object.
const LOCAL_TEXT_OF: (&str, &str) = (PROPERTY_OF.0, "localTextOf");
const LOCAL_TEXT: &str = "toLocaleString";
/// The ones that read the properties of a value of any type to validate it (048).
const VALIDATORS: [(&str, &str); 3] =
    [("rt:web/native.ts", "isValid"), ("rt:web/native.ts", "issuesOf"), ("rt:web/native.ts", "madeOf")];

/// What the use of a member tells of its receiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receivers {
    /// Its name only: every class with a member of that name.
    Names,
    /// Its type too: the classes whose instances the type admits, as devirtualization resolves calls.
    Types,
}

/// What a program reaches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    /// The functions that may run.
    pub functions: BTreeSet<FunctionId>,
    /// The classes something names.
    pub classes: BTreeSet<ClassId>,
    /// The classes that may have instances of their own.
    pub instantiated: BTreeSet<ClassId>,
    /// The bindings something reads or writes.
    pub bindings: BTreeSet<SymbolId>,
    /// Whether it reads properties of values of any type, by names that only the running program knows or to validate
    /// them, so every getter may run.
    pub reads_by_name: bool,
}

/// What the program of `model` reaches from its entry points and from `exports`, names other code calls: each one a
/// file and an exported name.
#[must_use]
pub fn reach(model: &Model<'_>, exports: &[(usize, String)], receivers: Receivers) -> Reach {
    reach_resolved(model, exports, receivers, None)
}

/// The same, with the methods each called member may be, by the node of the member, where they are known.
#[must_use]
pub fn reach_resolved(
    model: &Model<'_>,
    exports: &[(usize, String)],
    receivers: Receivers,
    resolved: Option<&BTreeMap<Node, Vec<FunctionId>>>,
) -> Reach {
    let mut walk = Walk {
        model,
        receivers,
        resolved,
        found: Reach::default(),
        pending: Vec::new(),
        members: BTreeSet::new(),
        admitted: HashMap::new(),
        readers: [PROPERTY_OF].into_iter().chain(VALIDATORS).filter_map(|name| exported(model, name)).collect(),
        told: BTreeSet::new(),
        local_text_of: exported(model, LOCAL_TEXT_OF),
    };
    walk.start(exports);
    loop {
        walk.follow();
        if !walk.reach_methods() {
            return walk.found;
        }
    }
}

struct Walk<'m, 'p> {
    model: &'m Model<'p>,
    receivers: Receivers,
    resolved: Option<&'m BTreeMap<Node, Vec<FunctionId>>>,
    found: Reach,
    pending: Vec<&'m Uses<'p>>,
    /// The members used so far: name, type of the receiver, whether from `super`.
    members: BTreeSet<(String, Option<TypeId>, bool)>,
    admitted: HashMap<TypeId, Admits>,
    /// The functions that read the properties of a value of any type.
    readers: Vec<SymbolId>,
    /// The names of the properties that the type guards called so far tell of.
    told: BTreeSet<&'m str>,
    /// The function that calls `toLocaleString`, which brings the data of the locales to the executable.
    local_text_of: Option<SymbolId>,
}

fn exported(model: &Model<'_>, (module, name): (&str, &str)) -> Option<SymbolId> {
    let module = model.program.modules.iter().find(|found| found.name == module)?;
    model.export(module.file, name)
}

impl Walk<'_, '_> {
    fn start(&mut self, exports: &[(usize, String)]) {
        let mut files = self.model.program.entries.clone();
        let mut seen = BTreeSet::new();
        while let Some(file) = files.pop() {
            if seen.insert(file)
                && let Some(module) = self.model.program.module(file)
            {
                files.extend(&module.imports);
                self.function(self.model.modules[&file]);
            }
        }
        for (file, name) in exports {
            if let Some(symbol) = self.model.export(*file, name) {
                self.symbol(symbol);
            }
        }
        // The code that turns an object with a `then` into a promise calls them.
        if let Some(functions) = &self.model.program.thenables {
            self.symbol(functions.adopted);
            self.symbol(functions.forwarded);
        }
        // The code of a generator calls them.
        if let Some(functions) = &self.model.program.generators {
            for symbol in [functions.made, functions.made_async, functions.yielded, functions.ended] {
                self.symbol(symbol);
            }
        }
        for name in IMPLICIT_MEMBERS.into_iter().filter(|name| *name != LOCAL_TEXT) {
            self.members.insert((name.to_owned(), None, false));
        }
    }

    fn function(&mut self, id: FunctionId) {
        if self.found.functions.insert(id) {
            self.pending.push(&self.model.uses[id]);
        }
    }

    /// Something uses the value of `symbol`.
    fn symbol(&mut self, symbol: SymbolId) {
        if let Some(function) = self.model.function_of(symbol) {
            self.function(function);
        }
        if let Some(class) = self.model.class_symbols.get(&symbol) {
            self.class(*class, true);
        }
        if self.found.bindings.insert(symbol)
            && let Some(uses) = self.model.binding_uses.get(&symbol)
        {
            self.pending.push(uses);
        }
    }

    /// Something names `class`, whose own code makes objects of it when `has_instances`.
    fn class(&mut self, class: ClassId, has_instances: bool) {
        // The runtime makes objects of the error classes too.
        let program = self.model.program;
        let has_instances = has_instances || program.declares_errors(program.classes[class].file);
        for ancestor in self.model.ancestry(class) {
            self.found.classes.insert(ancestor);
        }
        if !has_instances || !self.found.instantiated.insert(class) {
            return;
        }
        for ancestor in self.model.ancestry(class) {
            if let Some(info) = &self.model.classes[ancestor] {
                self.function(info.constructor);
            }
        }
    }

    fn follow(&mut self) {
        while let Some(uses) = self.pending.pop() {
            for (symbol, how) in &uses.names {
                match self.model.class_symbols.get(symbol) {
                    Some(class) if matches!(how, NameUse::Object | NameUse::Class) => {
                        self.found.bindings.insert(*symbol);
                        self.class(*class, false);
                    }
                    _ => self.symbol(*symbol),
                }
            }
            for id in &uses.functions {
                self.function(*id);
            }
            // A class expression is a value where it is written; a declared class waits for its name.
            for class in &uses.classes {
                let named = self.model.class_symbols.values().any(|c| c == class);
                if !named {
                    self.class(*class, true);
                }
            }
            for member in &uses.members {
                self.member(member);
            }
            self.told.extend(told_names(self.model, uses));
        }
    }

    fn member(&mut self, member: &MemberUse) {
        let called = member.kind == MemberUseKind::Called;
        if let Some(methods) = self.resolved.and_then(|r| r.get(&member.node)).filter(|_| called) {
            for method in methods.clone() {
                self.function(method);
            }
            return;
        }
        let receiver = match self.receivers {
            Receivers::Names => None,
            Receivers::Types => member.receiver,
        };
        self.members.insert((member.name.clone(), receiver, member.on_super));
        // `ns.f` names an export of a module.
        if let Some(symbol) = member.export {
            self.symbol(symbol);
        }
    }

    /// Reaches the methods the members used so far may be; whether any was new.
    fn reach_methods(&mut self) -> bool {
        let had_names = self.found.reads_by_name;
        let is_used = |symbol: &SymbolId| self.found.bindings.contains(symbol);
        let reads_by_name = self.readers.iter().any(is_used);
        let gives_local_texts = self.local_text_of.as_ref().is_some_and(is_used);
        self.found.reads_by_name |= reads_by_name;
        if gives_local_texts {
            self.members.insert((LOCAL_TEXT.to_owned(), None, false));
        }
        let mut reached = Vec::new();
        let used: Vec<(String, Option<TypeId>, bool)> = self.members.iter().cloned().collect();
        for class in self.found.instantiated.clone() {
            for (name, receiver, on_super) in &used {
                if self.admits_instance(*receiver, class) {
                    reached.extend(self.instance_methods(class, name, *on_super));
                }
            }
            let symbols = self.model.ancestry(class).into_iter().filter_map(|c| self.model.classes[c].as_ref());
            for info in symbols {
                // The iteration and disposal protocols call the members named after well-known symbols.
                let is_read = |m: &MethodInfo| {
                    let is_named = self.found.reads_by_name || self.told.contains(&*m.name);
                    is_named && m.kind == FunctionKind::Getter && !m.is_static
                };
                let implicit = info.methods.iter().filter(|m| m.name.starts_with("[Symbol.") || is_read(m));
                reached.extend(implicit.filter_map(|m| m.function));
            }
        }
        for class in self.found.classes.clone() {
            let Some(info) = &self.model.classes[class] else { continue };
            for method in info.methods.iter().filter(|m| m.is_static) {
                let used = used.iter().any(|(n, receiver, _)| *n == method.name && self.is_class(*receiver));
                reached.extend(method.function.filter(|_| used));
            }
        }
        let before = self.found.functions.len();
        for function in reached {
            self.function(function);
        }
        self.found.functions.len() > before || !had_names && self.found.reads_by_name
    }

    fn instance_methods(&self, class: ClassId, name: &str, on_super: bool) -> Vec<FunctionId> {
        let mut out = Vec::new();
        for ancestor in self.model.ancestry(class) {
            let Some(info) = &self.model.classes[ancestor] else { continue };
            let found = info.methods.iter().filter(|m| m.name == name && !m.is_static);
            let before = out.len();
            out.extend(found.filter_map(|m| m.function));
            // `super.name` reaches past the nearest one.
            if out.len() > before && !on_super {
                break;
            }
        }
        out
    }

    fn admits_instance(&mut self, receiver: Option<TypeId>, class: ClassId) -> bool {
        let Some(receiver) = receiver else { return true };
        let types = &self.model.program.types;
        let admitted = self.admitted.entry(receiver).or_insert_with(|| admits(types, receiver));
        admitted.object(types, &types.declared_properties(self.model.program.classes[class].instance))
    }

    /// Whether a value of type `receiver` may be a class.
    fn is_class(&self, receiver: Option<TypeId>) -> bool {
        let types = &self.model.program.types;
        receiver.is_none_or(|ty| {
            types.members(ty).iter().any(|m| {
                matches!(
                    types.get(*m),
                    Type::Class(_)
                        | Type::Error
                        | Type::Unknown
                        | Type::Param(_)
                        | Type::NonPrimitive
                        | Type::Object { .. }
                )
            })
        })
    }
}
