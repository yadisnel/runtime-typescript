//! The order that the modules of a program are hoisted in, and the hoisting of those that import each
//! other. No order gives each of them the types of the others, so they are hoisted in rounds: each round reads what the
//! one before it left, until a round changes nothing.

use std::collections::HashMap;

use rtc_swc::ast::{Decl, Module, ModuleDecl, ModuleItem, Stmt};
use rtc_swc::common::{BytePos, Span};

use crate::binder::{Checker, Symbol, UNNAMED};
use crate::intern::{Property, Signature, TypeId};
use crate::links::{LIBRARY, Links};

/// The rounds after which an alias that still changes is one that names itself through another module: its references
/// stay instances from then on, as those of an alias that names itself in its own module.
const ROUNDS_OF_ALIASES: usize = 4;

/// The symbols that the modules of a cycle declare at their top level.
#[derive(Clone, Debug, Default)]
pub(crate) struct CycleSymbols {
    /// Each by its file, its name, where it is declared, and its turn among those of the file without a name.
    known: HashMap<(usize, String, BytePos, usize), usize>,
    /// How many without a name the round has declared in the module being hoisted.
    unnamed: usize,
}

/// What a round of the hoisting of a cycle leaves for the modules that read it.
#[derive(Debug, Default, PartialEq)]
struct Hoisting {
    /// The types of the symbols declared at the top level, by index.
    symbols: Vec<(usize, TypeId)>,
    /// The type behind each generic type, class, interface and alias that names itself.
    bodies: Vec<(u32, TypeId)>,
    /// The type of each other alias, by where it is declared.
    aliases: Vec<((usize, BytePos), TypeId)>,
    classes: Vec<ClassParts>,
}

/// The parts of a class that others read: its index, its instances, its base, its static side and its constructor.
type ClassParts = (u32, TypeId, Option<u32>, Vec<Property>, Signature);

impl Checker {
    /// Hoists the modules of `group`: one, or those of a cycle.
    pub(crate) fn hoist_group(&mut self, group: &[usize], modules: &[Option<Module>], hoisted: &mut [bool]) {
        let parsed = |index: &usize| modules[*index].as_ref().map(|module| (*index, module));
        let members: Vec<(usize, &Module)> = group.iter().filter_map(parsed).collect();
        for (index, module) in &members {
            self.enter_module(*index);
            self.check_constraint_cycles(module);
            self.leave_module();
        }
        if group.len() == 1 {
            self.hoist_once(&members, hoisted);
        } else {
            self.hoist_cycle(&members, hoisted);
        }
        for index in group {
            hoisted[*index] = true;
        }
    }

    /// Hoists each of `members` after binding what it imports from the modules hoisted before it.
    fn hoist_once(&mut self, members: &[(usize, &Module)], hoisted: &mut [bool]) {
        for (index, module) in members {
            if let Some(symbols) = &mut self.declared.cycle_symbols {
                symbols.unnamed = 0;
                // The modules hoisted before this one have read what it left in the last round.
                let info = &mut self.modules[*index];
                info.scope = None;
                info.star.clear();
                info.type_star.clear();
            }
            self.enter_module(*index);
            self.bind_early_imports(module, hoisted);
            self.hoist_module(module);
            self.collect_exports(*index, module);
            self.leave_module();
            hoisted[*index] = true;
        }
    }

    /// Hoists the modules of a cycle until a round changes nothing. Only the last round reports what it finds.
    fn hoist_cycle(&mut self, members: &[(usize, &Module)], hoisted: &mut [bool]) {
        let (reported, imported) = (self.diagnostics.len(), self.declared.imported.len());
        // A class that extends one of another module takes a round, and so does each alias on the way to a type.
        let most = ROUNDS_OF_ALIASES + members.iter().map(|(_, module)| module.body.len()).sum::<usize>();
        let mut previous = Hoisting::default();
        self.declared.cycle_symbols = Some(CycleSymbols::default());
        for round in 0..=most {
            self.diagnostics.truncate(reported);
            self.declared.imported.truncate(imported);
            self.forget_hoisting(members);
            let first = self.symbols.len();
            self.hoist_once(members, hoisted);
            let current = self.hoisting(members);
            if current == previous {
                break;
            }
            if round >= ROUNDS_OF_ALIASES {
                self.tie_aliases(&previous, &current);
            }
            // What the parts inside the declarations declare, they declare again in the next round.
            let inner = (first..self.symbols.len()).filter(|index| self.symbols[*index].depth > 1);
            self.declared.late_symbols.extend(inner.map(|index| index..index + 1));
            previous = current;
        }
        self.declared.cycle_symbols = None;
    }

    /// Forgets what the round before this one found in `members` that the next one finds again.
    fn forget_hoisting(&mut self, members: &[(usize, &Module)]) {
        let is_member = |file: usize| members.iter().any(|(index, _)| *index == file);
        self.early_imports.retain(|(file, _)| !is_member(*file));
        let classes = &self.classes;
        self.declared.inferred_members.retain(|(class, ..), _| !is_member(classes[*class as usize].file));
    }

    /// What the round that ends leaves in `members`.
    fn hoisting(&self, members: &[(usize, &Module)]) -> Hoisting {
        let is_member = |file: usize| members.iter().any(|(index, _)| *index == file);
        let known = self.declared.cycle_symbols.iter().flat_map(|symbols| symbols.known.values());
        let mut symbols: Vec<(usize, TypeId)> = known.map(|index| (*index, self.symbols[*index].ty)).collect();
        symbols.sort_unstable();
        let generics = self.generic_ids.iter().filter(|((file, _), _)| is_member(*file));
        let mut bodies: Vec<(u32, TypeId)> =
            generics.map(|(_, generic)| (*generic, self.types.generic_body(*generic))).collect();
        bodies.sort_unstable();
        let aliases = members.iter().flat_map(|(index, module)| {
            let scope = self.modules[*index].scope.as_ref();
            aliases_of(module).filter_map(move |(name, span)| Some(((*index, span.lo), scope?.type_of(name)?)))
        });
        let classes = (0_u32..).zip(&self.classes).filter(|(_, class)| is_member(class.file));
        let parts =
            classes.map(|(id, class)| (id, class.instance, class.base, class.statics.clone(), class.construct.clone()));
        Hoisting { symbols, bodies, aliases: aliases.collect(), classes: parts.collect() }
    }

    /// Makes the references to the aliases that `current` has with another type than `previous` stay instances.
    fn tie_aliases(&mut self, previous: &Hoisting, current: &Hoisting) {
        let changed = current.aliases.iter().filter(|alias| !previous.aliases.contains(alias));
        self.declared.recursive_aliases.extend(changed.map(|(place, _)| *place));
    }

    /// Adds `symbol`, or puts it in the place that it had in the round before this one, and gives its index.
    pub(crate) fn place_symbol(&mut self, symbol: Symbol) -> usize {
        let next = self.symbols.len();
        let is_inner = symbol.depth != 1 || self.declared.late_marks.is_some();
        let Some(symbols) = self.declared.cycle_symbols.as_mut().filter(|_| !is_inner) else {
            self.symbols.push(symbol);
            return next;
        };
        let turn = if symbol.name == UNNAMED { symbols.unnamed } else { 0 };
        symbols.unnamed += usize::from(symbol.name == UNNAMED);
        let key = (symbol.file, symbol.name.clone(), symbol.decl.lo, turn);
        let index = *symbols.known.entry(key).or_insert(next);
        if index == next {
            self.symbols.push(symbol);
            return next;
        }
        self.symbols[index] = symbol;
        self.overloaded.remove(&index);
        self.declared.expandos.remove(&index);
        self.declared.late_expandos.remove(&index);
        self.declared.expando_assignments.retain(|(function, _), _| *function != index);
        self.declared.namespace_exports.remove(&index);
        self.declared.type_only_exports.remove(&index);
        index
    }
}

/// The aliases without type parameters that `module` declares, with the span of their names.
fn aliases_of(module: &Module) -> impl Iterator<Item = (&str, Span)> {
    module.body.iter().filter_map(|item| {
        let decl = match item {
            ModuleItem::Stmt(Stmt::Decl(decl)) => decl,
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => &export.decl,
            _ => return None,
        };
        let Decl::TsTypeAlias(alias) = decl else { return None };
        alias.type_params.is_none().then_some((&*alias.id.sym, alias.id.span))
    })
}

/// The modules in the order to hoist them, each after those it imports; the ones that import each other, directly or
/// through others, make one group.
pub(crate) fn hoisting_groups(links: &Links, modules: &[Option<Module>]) -> Vec<Vec<usize>> {
    groups_of((0..modules.len()).map(|index| imported(links, modules, index)).collect())
}

/// The modules that the one at `index` takes names or types from.
fn imported(links: &Links, modules: &[Option<Module>], index: usize) -> Vec<usize> {
    let module = modules[index].as_ref();
    let written = module.into_iter().flat_map(|m| &m.body).filter_map(source).filter_map(|s| links.target(index, s));
    let types = module.into_iter().flat_map(|m| crate::import_types::imported_by_types(m, links, index));
    written.chain(types).collect()
}

/// The groups of the library that lead to nothing of the program, and then the other ones in the order of `groups`. The
/// order of the first ones depends on nothing that the program has.
pub(crate) fn library_first(
    checker: &Checker,
    modules: &[Option<Module>],
    groups: Vec<Vec<usize>>,
) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
    let mut of_library: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut own = Vec::new();
    for group in groups {
        let imported = |index: &usize| imported(&checker.links, modules, *index);
        let imports: Vec<(usize, Vec<usize>)> = group.iter().map(|index| (*index, imported(index))).collect();
        // Each group comes after those it imports.
        let is_known = |index: &usize| group.contains(index) || of_library.contains_key(index);
        let is_first = |(index, imports): &(usize, Vec<usize>)| {
            checker.modules[*index].name.starts_with(LIBRARY) && imports.iter().all(is_known)
        };
        if imports.iter().all(is_first) {
            of_library.extend(imports);
        } else {
            own.push(group);
        }
    }
    let alone = (0..modules.len()).map(|index| of_library.get(&index).cloned().unwrap_or_default()).collect();
    let mut library = groups_of(alone);
    library.retain(|group| of_library.contains_key(&group[0]));
    (library, own)
}

/// The groups of the modules that import each other, given what each one imports.
fn groups_of(deps: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
    let mut walk = Walk { places: vec![None; deps.len()], deps, ..Walk::default() };
    for start in 0..walk.deps.len() {
        if walk.places[start].is_none() {
            walk.visit(start);
        }
    }
    walk.groups
}

/// The walk of Tarjan's algorithm for strongly connected components.
#[derive(Debug, Default)]
struct Walk {
    /// The modules that each one imports.
    deps: Vec<Vec<usize>>,
    /// The turn in which each module was reached.
    places: Vec<Option<usize>>,
    reached: usize,
    /// The modules reached whose group is not known.
    open: Vec<usize>,
    /// The modules in the order they were left: after those they import.
    left: Vec<usize>,
    groups: Vec<Vec<usize>>,
}

impl Walk {
    /// Visits `module` and gives the first turn of the open modules that it leads to.
    fn visit(&mut self, module: usize) -> usize {
        let place = self.reached;
        self.places[module] = Some(place);
        self.reached += 1;
        let start = self.open.len();
        self.open.push(module);
        let mut first = place;
        for dep in self.deps[module].clone() {
            match self.places[dep] {
                None => first = first.min(self.visit(dep)),
                Some(turn) if self.open.contains(&dep) => first = first.min(turn),
                Some(_) => {}
            }
        }
        self.left.push(module);
        if first == place {
            let group = self.open.split_off(start);
            self.groups.push(self.left.iter().copied().filter(|left| group.contains(left)).collect());
        }
        first
    }
}

/// The modules that `module` takes names from.
pub(crate) fn sources(module: &Module) -> impl Iterator<Item = &str> {
    // An import for its effects gives no name: it may be of a file that is no module.
    let gives_names = |item: &&ModuleItem| !matches!(item, ModuleItem::ModuleDecl(ModuleDecl::Import(import)) if import.specifiers.is_empty());
    module.body.iter().filter(gives_names).filter_map(source)
}

/// The module an import or a re-export names.
fn source(item: &ModuleItem) -> Option<&str> {
    let ModuleItem::ModuleDecl(decl) = item else { return None };
    let source = match decl {
        ModuleDecl::Import(import) => &import.src,
        ModuleDecl::ExportNamed(named) => named.src.as_ref()?,
        ModuleDecl::ExportAll(all) => &all.src,
        _ => return None,
    };
    source.value.as_str()
}

#[cfg(test)]
mod tests {
    use super::groups_of;

    #[test]
    fn a_module_comes_after_those_it_imports() {
        assert_eq!(groups_of(vec![vec![1, 2], vec![2], vec![]]), [[2], [1], [0]]);
    }

    #[test]
    fn modules_that_import_each_other_make_one_group() {
        assert_eq!(groups_of(vec![vec![1], vec![2, 3], vec![1], vec![]]), [vec![3], vec![2, 1], vec![0]]);
    }

    #[test]
    fn a_group_already_left_does_not_join_a_later_one() {
        assert_eq!(groups_of(vec![vec![1], vec![0], vec![0, 3], vec![2]]), [vec![1, 0], vec![3, 2]]);
    }
}
