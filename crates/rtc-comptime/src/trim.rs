//! The part of a program that its calls of `comptime` need: the functions they reach, with the declarations
//! that give their bindings a value. Its text is what the results are cached by, so a change in the rest of the program
//! runs nothing again.

use std::collections::{BTreeSet, HashMap, HashSet};

use rtc_ir::{Function, Initializers, Module, Op, Program, import};
use rtc_lower::{CHANGING, is_library};

/// The start of the name that the compiler gives to a binding of its own, after that of the module.
const OWN: &str = "#@";
/// What ends the name of the binding that says whether another one has its value.
const READY: &str = ".@ready";

/// The names of the functions that `op` names.
pub(crate) fn named(op: &Op) -> Option<&str> {
    match op {
        Op::Call { function, .. } | Op::MakeClosure { function, .. } => Some(function),
        Op::PromiseWait { resume, .. } => Some(resume),
        _ => None,
    }
}

pub(crate) fn ops(function: &Function) -> impl Iterator<Item = &Op> {
    function.blocks.iter().flat_map(|block| &block.insts).map(|inst| &inst.op)
}

/// The functions that give a value to the bindings, by the name of the binding.
struct Preparations<'p> {
    by_binding: HashMap<&'p str, Vec<&'p str>>,
    /// All of them, in the order in which they run.
    order: Vec<&'p str>,
}

impl<'p> Preparations<'p> {
    /// Those of `program`. The name of one of its modules has `prepare` after the name of the module.
    fn new(program: &'p Program, prepare: &str) -> Self {
        let mut found = Self { by_binding: HashMap::new(), order: Vec::new() };
        for module in &program.modules {
            let initializer = format!("{}#@init", module.name);
            for function in &module.functions {
                // The top level of a module of the library runs whole.
                let is_one = if is_library(&module.name) {
                    function.name == initializer
                } else {
                    let number = function.name.strip_prefix(&*module.name).and_then(|name| name.strip_prefix(prepare));
                    // The functions that are written in a declaration have its name and more.
                    number.is_some_and(|number| !number.contains('.'))
                };
                if !is_one {
                    continue;
                }
                found.order.push(&function.name);
                for op in ops(function) {
                    if let Op::StoreGlobal { global, .. } = op {
                        let binding = &*module.globals[*global as usize].name;
                        found.by_binding.entry(binding).or_default().push(&function.name);
                    }
                }
            }
        }
        found
    }
}

/// The program that `functions` need.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trimmed {
    /// Its modules with what is reached of each one. Its initializers are the declarations reached.
    pub program: Program,
    /// The bindings of the program that are read and have no declaration that the build can run.
    pub unknown: BTreeSet<String>,
    /// Those that the program assigns again. Each process has them with the value of their declaration at first.
    pub changing: BTreeSet<String>,
    /// The functions of the modules of the program that only the build may need: those reached and those that run a
    /// declaration.
    pub removable: BTreeSet<String>,
}

struct Trim<'p> {
    from: &'p Program,
    places: HashMap<&'p str, (usize, &'p Function)>,
    preparations: Preparations<'p>,
    out: Trimmed,
    /// How many vtables of each module are followed.
    vtables: Vec<usize>,
    seen: HashSet<String>,
    pending: Vec<String>,
}

/// The part of `program` that `functions` reach. `prepare` is what the names of the functions that run a declaration
/// have after that of their module.
#[must_use]
pub fn trim(program: &Program, functions: &[&str], prepare: &str) -> Trimmed {
    let all = program.modules.iter().enumerate();
    let all = all.flat_map(|(at, module)| module.functions.iter().map(move |f| (&*f.name, (at, f))));
    let empty = |module: &Module| Module {
        name: module.name.clone(),
        files: vec![module.name.clone()],
        reads_throw: module.reads_throw,
        ..Module::default()
    };
    let modules: Vec<Module> = program.modules.iter().map(empty).collect();
    let mut trim = Trim {
        from: program,
        places: all.collect(),
        preparations: Preparations::new(program, prepare),
        vtables: vec![0; modules.len()],
        out: Trimmed {
            program: Program { modules, initializers: Initializers::Each(Vec::new()), ..Program::default() },
            unknown: BTreeSet::new(),
            changing: BTreeSet::new(),
            removable: BTreeSet::new(),
        },
        seen: HashSet::new(),
        pending: functions.iter().map(|name| (*name).to_owned()).collect(),
    };
    while let Some(name) = trim.pending.pop() {
        if trim.seen.insert(name.clone()) {
            trim.function(&name);
        }
    }
    trim.finish()
}

impl Trim<'_> {
    fn function(&mut self, name: &str) {
        let Some(&(at, function)) = self.places.get(name) else { return };
        let from = &self.from.modules[at];
        let to = &mut self.out.program.modules[at];
        let copy = import::function(from, to, function.clone());
        to.functions.push(copy);
        self.pending.extend(ops(function).filter_map(named).map(str::to_owned));
        let slots = to.vtables[self.vtables[at]..].iter().flat_map(|vtable| &vtable.slots);
        self.pending.extend(slots.filter_map(|slot| slot.function.clone()));
        self.vtables[at] = to.vtables.len();
        for op in ops(function) {
            if let Op::LoadGlobal(global) = op {
                self.binding(&from.globals[*global as usize].name);
            }
        }
    }

    fn binding(&mut self, name: &str) {
        match self.preparations.by_binding.get(name) {
            Some(functions) => {
                if functions.iter().any(|function| function.contains(CHANGING)) {
                    self.out.changing.insert(name.trim_end_matches(READY).to_owned());
                }
                self.pending.extend(functions.iter().map(|name| (*name).to_owned()));
            }
            None if is_library(name) || name.contains(OWN) => {}
            None => drop(self.out.unknown.insert(name.trim_end_matches(READY).to_owned())),
        }
    }

    fn finish(mut self) -> Trimmed {
        let seen = &self.seen;
        let order = self.preparations.order.iter().filter(|name| seen.contains(**name)).map(|name| (*name).to_owned());
        self.out.program.initializers = Initializers::Each(order.collect());
        let order = self.preparations.order.iter().copied();
        let reached = seen.iter().map(String::as_str).chain(order);
        self.out.removable = reached.filter(|name| !is_library(name)).map(str::to_owned).collect();
        for (module, from) in self.out.program.modules.iter_mut().zip(&self.from.modules) {
            // What a module imports from itself is its own.
            for global in &mut module.globals {
                global.external = !from.globals.iter().any(|own| own.name == global.name && !own.external);
            }
            let own: HashSet<&String> = module.functions.iter().map(|function| &function.name).collect();
            module.declarations.retain(|declaration| !own.contains(&declaration.name));
        }
        // A binding that another module declares is there also when no function of its module is reached.
        self.declare_bindings();
        self.out.program.modules.retain(|module| !module.functions.is_empty() || !module.globals.is_empty());
        self.out
    }

    fn declare_bindings(&mut self) {
        let modules = &self.out.program.modules;
        let used: BTreeSet<String> =
            modules.iter().flat_map(|m| &m.globals).filter(|g| g.external).map(|g| g.name.clone()).collect();
        for (module, from) in self.out.program.modules.iter_mut().zip(&self.from.modules) {
            for global in from.globals.iter().filter(|own| !own.external && used.contains(&own.name)) {
                if !module.globals.iter().any(|known| known.name == global.name) {
                    let ty = import::ty(from, module, &global.ty);
                    module.globals.push(rtc_ir::Global { name: global.name.clone(), ty, external: false });
                }
            }
        }
    }
}
