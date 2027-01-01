//! What a call of `comptime` may take and give (`contracts/serializable.md`): its closure uses only
//! what the build has too, and its result can be written in the executable.

use std::collections::{BTreeSet, HashSet};

use rtc_analysis::model::{FunctionId, FunctionKind, Model, Node};
use rtc_analysis::uses::Uses;
use rtc_swc::common::Span;
use rtc_types::intern::{Place, Type, TypeId};
use rtc_types::ir::{Program, SymbolId};

use crate::find::Site;

/// Something that a call of `comptime` may not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The closure uses a variable that has no value during the build, or none that is known (`comptime::capture`).
    Capture {
        /// The name of the variable; none when the function itself is not known.
        name: Option<String>,
    },
    /// The result cannot be written in the executable (`comptime::not-serializable`).
    NotSerializable {
        /// The path of the part of the result, empty for the whole.
        path: String,
        /// Its type, as messages show it.
        ty: String,
    },
}

/// What is refused, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The place to show.
    pub node: Node,
    /// What is wrong.
    pub refused: Refused,
}

/// The collections of the language, whose objects are written when what they hold is. They find an object by its address,
/// which is another one in each process, so an object is no key of theirs.
const COLLECTIONS: [&str; 2] = ["Map", "Set"];
/// The other objects of the language that are written. The rest hold what only a running program has.
const VALUES: [&str; 3] = ["Date", "URL", "Uint8Array"];
/// How many types one inside another a result may have. A generic type that uses itself with a longer argument has no
/// last one.
const MOST_LEVELS: usize = 100;
/// How many types a result may have in all. One that uses itself twice in that way doubles them at each level.
const MOST_TYPES: usize = 10_000;

/// The variables that the closure of `site` may not use.
#[must_use]
pub fn captures(model: &Model<'_>, site: &Site<'_>, sites: &[Site<'_>]) -> Vec<Problem> {
    let Some(function) = site.function else {
        return vec![Problem { node: site.node, refused: Refused::Capture { name: None } }];
    };
    let inside = inside(model, function);
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    if uses_this(model, function) {
        out.push(Problem { node: site.node, refused: Refused::Capture { name: Some("this".to_owned()) } });
    }
    for (symbol, span) in inside.iter().flat_map(|id| names(&model.uses[*id])) {
        if seen.insert(symbol) && !is_known(model, symbol, &inside, sites) {
            let name = Some(model.program.symbols[symbol].name.clone());
            let node = span.map_or(site.node, |span| Node::new(site.node.file, span));
            out.push(Problem { node, refused: Refused::Capture { name } });
        }
    }
    out
}

/// `function` and the functions written in it.
fn inside(model: &Model<'_>, function: FunctionId) -> BTreeSet<FunctionId> {
    let is_inside = |id: FunctionId| {
        let parents = std::iter::successors(Some(id), |id| model.functions[*id].parent);
        parents.into_iter().any(|parent| parent == function)
    };
    (0..model.functions.len()).filter(|id| is_inside(*id)).collect()
}

/// Whether an arrow function, or one written in it, uses the `this` or the `super` of the code around it.
fn uses_this(model: &Model<'_>, id: FunctionId) -> bool {
    let is_arrow = |id: FunctionId| model.functions[id].kind == FunctionKind::Arrow;
    let mut within = (id + 1..model.functions.len()).filter(|f| model.functions[*f].parent == Some(id));
    is_arrow(id) && (model.uses[id].uses_this || within.any(|f| uses_this(model, f)))
}

/// The names a function uses, each with where when it is read as a value.
fn names(uses: &Uses<'_>) -> Vec<(SymbolId, Option<Span>)> {
    let place = |symbol: SymbolId| uses.values.iter().find(|(of, _)| *of == symbol).map(|(_, span)| *span);
    uses.names.iter().map(|(symbol, _)| (*symbol, place(*symbol))).collect()
}

/// Whether the build has the value of `symbol` for a closure whose functions are `inside`.
fn is_known(model: &Model<'_>, symbol: SymbolId, inside: &BTreeSet<FunctionId>, sites: &[Site<'_>]) -> bool {
    match model.owner(symbol) {
        Some(owner) if inside.contains(&owner) => true,
        Some(owner) if model.functions[owner].kind != FunctionKind::Module => {
            sites.iter().any(|site| site.constant == Some(symbol))
        }
        _ => !model.is_assigned(symbol),
    }
}

/// The part of a result of type `ty`, that of the call at `node`, that is not serializable.
#[must_use]
pub fn result(program: &mut Program, node: Node, ty: TypeId) -> Option<Problem> {
    let mut walk = Walk { program, seen: HashSet::new(), levels: 0, is_endless: false };
    let found = walk.refused(ty, "");
    // The deepest type of an endless one says less than the whole.
    let (path, ty) = if walk.is_endless { (String::new(), ty) } else { found? };
    let ty = program.types.display(ty);
    Some(Problem { node, refused: Refused::NotSerializable { path, ty } })
}

struct Walk<'p> {
    program: &'p mut Program,
    /// The types met, which a type that names itself meets again.
    seen: HashSet<TypeId>,
    /// How many types are open around the one that is looked at.
    levels: usize,
    /// Whether the walk ended before the types did.
    is_endless: bool,
}

impl Walk<'_> {
    /// The first part of `ty`, at `path`, that is not serializable.
    fn refused(&mut self, ty: TypeId, path: &str) -> Option<(String, TypeId)> {
        if !self.seen.insert(ty) {
            return None;
        }
        if self.levels == MOST_LEVELS || self.seen.len() > MOST_TYPES {
            self.is_endless = true;
            return Some((path.to_owned(), ty));
        }
        self.levels += 1;
        let found = self.refused_in(ty, path);
        self.levels -= 1;
        found
    }

    /// The same for a type that was not met before.
    fn refused_in(&mut self, ty: TypeId, path: &str) -> Option<(String, TypeId)> {
        if self.program.types.promised(ty).is_some() {
            return Some((path.to_owned(), ty));
        }
        if let Some((name, arguments)) = self.program.library_interface(ty) {
            return if COLLECTIONS.contains(&name) {
                let key = arguments.first().filter(|key| self.has_identity(**key));
                key.map(|key| (path.to_owned(), *key)).or_else(|| self.all(&arguments, |_| path.to_owned()))
            } else {
                (!VALUES.contains(&name)).then(|| (path.to_owned(), ty))
            };
        }
        let opened = self.program.types.expand(ty);
        match self.program.types.get(opened).clone() {
            Type::Unknown
            | Type::NonPrimitive
            | Type::Symbol
            | Type::Param(_)
            | Type::Class(_)
            | Type::Utility { .. } => Some((path.to_owned(), ty)),
            Type::Array { element, .. } => self.refused(element, &format!("{path}[]")),
            Type::Tuple { elements, .. } => self.all(&elements, |at| format!("{path}[{at}]")),
            Type::Union(members) | Type::Intersection(members) => self.all(&members, |_| path.to_owned()),
            Type::Object { calls, .. } if !calls.is_empty() => Some((path.to_owned(), ty)),
            Type::Object { .. } => self.properties(opened, path),
            _ => None,
        }
    }

    /// Whether a value of type `ty` may be an object, which is the same only as itself.
    fn has_identity(&mut self, ty: TypeId) -> bool {
        let opened = self.program.types.expand(ty);
        match self.program.types.get(opened).clone() {
            Type::Array { .. } | Type::Tuple { .. } | Type::Object { .. } | Type::Intersection(_) => true,
            Type::Union(members) => members.iter().any(|member| self.has_identity(*member)),
            _ => false,
        }
    }

    fn all(&mut self, types: &[TypeId], path: impl Fn(usize) -> String) -> Option<(String, TypeId)> {
        types.iter().enumerate().find_map(|(at, ty)| self.refused(*ty, &path(at)))
    }

    /// The same for the properties an object of type `ty` holds itself. Methods are code of its class.
    fn properties(&mut self, ty: TypeId, path: &str) -> Option<(String, TypeId)> {
        let own = self.program.types.declared_properties(ty).into_iter().filter(|p| p.place == Place::Own);
        for property in own {
            let path = format!("{path}.{}", property.name);
            if let Some(found) = self.refused(property.ty, path.trim_start_matches('.')) {
                return Some(found);
            }
        }
        None
    }
}
