//! The instantiations of the program: each class and each function with its type arguments, and the name
//! its code has in the IR.

use std::collections::{BTreeMap, HashMap, HashSet};

use rtc_analysis::Analysis;
use rtc_analysis::model::{ClassId, FunctionId, FunctionKind, Model};
use rtc_analysis::mono;
use rtc_analysis::shapes::ShapeId;
use rtc_analysis::subst::Env;
use rtc_types::intern::{Interner, TypeId};

use crate::overloads::{entry_name, implements};

/// The index of a class with its type arguments in [`Instances::classes`].
pub(crate) type ClassKey = usize;

/// A class with its type arguments.
#[derive(Clone, Debug)]
pub(crate) struct ClassInstance {
    pub class: ClassId,
    pub env: Env,
    /// The class it extends.
    pub base: Option<ClassKey>,
    /// The shape of its objects.
    pub shape: ShapeId,
    pub name: String,
}

/// The classes with objects, and the functions with code of their own: the others are written where a closure is made.
#[derive(Debug, Default)]
pub(crate) struct Instances {
    pub classes: Vec<ClassInstance>,
    /// The classes that extend each one, at any distance, in their order.
    below: Vec<Vec<ClassKey>>,
    keys: HashMap<(ClassId, Env), ClassKey>,
    shapes: BTreeMap<ShapeId, ClassKey>,
    /// The type arguments of each function, in the order the analysis found them, with its name.
    pub functions: HashMap<FunctionId, Vec<(Env, String)>>,
    /// The name of each class without its type arguments, for its statics.
    pub class_names: Vec<String>,
    /// The names of the functions with code of their own.
    names: HashSet<String>,
}

/// The names given so far, to tell apart those that would be the same.
#[derive(Default)]
struct Names(HashMap<String, usize>);

impl Names {
    fn unique(&mut self, name: String) -> String {
        let count = self.0.entry(name.clone()).or_default();
        *count += 1;
        if *count == 1 { name } else { format!("{name}@{count}") }
    }
}

impl Instances {
    /// `declared` are the functions declared at the top level of a module.
    pub fn new(analysis: &Analysis<'_>, types: &mut Interner, declared: &HashSet<FunctionId>) -> Self {
        let model = &analysis.model;
        let mut names = Names::default();
        let class_names: Vec<String> =
            (0..model.classes.len()).map(|class| names.unique(class_path(model, class))).collect();
        let mut out = Self { class_names, ..Self::default() };
        for (class, env) in &analysis.mono.classes {
            let arguments: Vec<TypeId> = env.iter().map(|(_, ty)| *ty).collect();
            let Some(shape) = analysis.shapes.classes.get(&(*class, arguments)) else { continue };
            let key = out.classes.len();
            let own = model.classes[*class].as_ref().map_or(0, |info| info.type_params.len());
            let name = format!("{}{}", out.class_names[*class], suffix(types, &env[env.len() - own..]));
            let name = if own == env.len() && own == 0 { name } else { names.unique(name) };
            out.classes.push(ClassInstance { class: *class, env: env.clone(), base: None, shape: *shape, name });
            out.keys.insert((*class, env.clone()), key);
            out.shapes.insert(*shape, key);
        }
        for key in 0..out.classes.len() {
            let ClassInstance { class, env, .. } = out.classes[key].clone();
            let base = mono::base(model, types, class, &env);
            out.classes[key].base = base.and_then(|base| out.keys.get(&base).copied());
        }
        out.below = vec![Vec::new(); out.classes.len()];
        for key in 0..out.classes.len() {
            let above: Vec<ClassKey> = out.line(key).skip(1).collect();
            for above in above {
                out.below[above].push(key);
            }
        }
        for instance in &analysis.mono.instances {
            let is_live = analysis.live.functions.contains(&instance.function);
            if !is_live
                || !(declared.contains(&instance.function) || is_apart(model, instance.function))
                || !instance.is_asked
            {
                continue;
            }
            let name = out.function_name(model, types, instance.function, &instance.env);
            let name = names.unique(name);
            let name = if implements(model, instance.function) { entry_name(&name) } else { name };
            out.names.insert(name.clone());
            if analysis.escape.for_requests.functions.contains(&instance.function) {
                out.names.insert(for_requests(&name));
            }
            out.functions.entry(instance.function).or_default().push((instance.env.clone(), name));
        }
        out
    }

    fn function_name(&self, model: &Model<'_>, types: &Interner, id: FunctionId, env: &Env) -> String {
        let info = &model.functions[id];
        let own = suffix(types, &env[env.len() - info.type_params.len()..]);
        let Some(class) = info.class else { return format!("{}{own}", function_path(model, id)) };
        let owner = match self.keys.get(&(class, env[..env.len() - info.type_params.len()].to_vec())) {
            Some(key) if !info.is_static => &self.classes[*key].name,
            _ => &self.class_names[class],
        };
        let added = if is_written(model, id) { "" } else { ADDED };
        let place = if info.is_static { "@static." } else { "" };
        let name = model.program.written_name(info.node.file, &info.name);
        match info.kind {
            FunctionKind::Constructor => format!("{owner}.@constructor"),
            FunctionKind::Getter => format!("{owner}.{added}{place}@get.{name}"),
            FunctionKind::Setter => format!("{owner}.{added}{place}@set.{name}"),
            _ => format!("{owner}.{added}{place}{name}{own}"),
        }
    }

    /// The class `class` with the type arguments `env`; none when the program makes no object of it.
    pub fn key(&self, class: ClassId, env: &Env) -> Option<ClassKey> {
        self.keys.get(&(class, env.clone())).copied()
    }

    /// The class of the objects of `shape`.
    pub fn of_shape(&self, shape: ShapeId) -> Option<ClassKey> {
        self.shapes.get(&shape).copied()
    }

    /// The class `key` and its ancestors, the class first.
    pub fn ancestry(&self, key: ClassKey) -> Vec<ClassKey> {
        self.line(key).collect()
    }

    /// The same, one after another.
    pub fn line(&self, key: ClassKey) -> impl Iterator<Item = ClassKey> {
        std::iter::successors(Some(key), |key| self.classes[*key].base)
    }

    /// The classes that extend `key`, at any distance.
    pub fn below(&self, key: ClassKey) -> &[ClassKey] {
        &self.below[key]
    }

    /// The name of the code of `function` with the type arguments `env`; none when nothing runs it.
    pub fn name_of(&self, function: FunctionId, env: &Env) -> Option<&str> {
        let found = self.functions.get(&function)?.iter().find(|(e, _)| e == env)?;
        Some(&found.1)
    }

    /// Whether a function with code of its own has this name.
    pub fn is_name(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}

/// The name of the version for requests of the function `name`, which no stack tells apart.
pub(crate) fn for_requests(name: &str) -> String {
    format!("{name}.@request")
}

/// Whether the code of `id`, which is not a declaration of a module, is apart from the closure that makes it: a member
/// of a class, or a generic function.
fn is_apart(model: &Model<'_>, id: FunctionId) -> bool {
    model.functions[id].class.is_some() || !model.functions[id].type_params.is_empty()
}

/// Goes before the name of a function that the compiler writes for a decorator, which no stack shows.
pub(crate) const ADDED: &str = "@decorated.";

/// Whether the program has the code of the function `id`, which the compiler may write for a decorator.
fn is_written(model: &Model<'_>, id: FunctionId) -> bool {
    let info = &model.functions[id];
    let is_whole = matches!(info.kind, FunctionKind::Module | FunctionKind::Constructor);
    is_whole || model.program.is_written(info.node.file, info.node.hi)
}

/// The type arguments `env` as the end of a name.
fn suffix(types: &Interner, env: &[(String, TypeId)]) -> String {
    let shown: Vec<String> = env.iter().map(|(_, ty)| types.display(*ty)).collect();
    if shown.is_empty() { String::new() } else { format!("<{}>", shown.join(", ")) }
}

/// The name of what is written in the function `parent`, up to its own.
fn prefix(model: &Model<'_>, parent: Option<FunctionId>) -> String {
    let Some(parent) = parent else { return String::new() };
    match model.functions[parent].kind {
        FunctionKind::Module => format!("{}#", model.functions[parent].name),
        _ => format!("{}.", function_path(model, parent)),
    }
}

fn function_path(model: &Model<'_>, id: FunctionId) -> String {
    let info = &model.functions[id];
    let name = model.program.written_name(info.node.file, &info.name);
    let name = if name.is_empty() { "@function" } else { name };
    let added = if is_written(model, id) { "" } else { ADDED };
    match info.class {
        Some(class) => format!("{}.{added}{name}", class_path(model, class)),
        None => format!("{}{added}{name}", prefix(model, info.parent)),
    }
}

fn class_path(model: &Model<'_>, class: ClassId) -> String {
    let info = model.classes[class].as_ref();
    let name = info.map_or("", |info| info.name.as_str());
    let name = if name.is_empty() { "@class" } else { name };
    format!("{}{name}", prefix(model, info.map(|info| info.parent)))
}
