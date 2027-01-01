//! Where the program takes what the library has only for the server. What is wrong inside a module of `std/` is not for
//! the person who reads the error, so it goes to the import, or to the call, of the program that leads there.

use std::collections::HashSet;

use rtc_swc::ast::{Callee, Decl, Expr, Pat, Stmt};
use rtc_swc::common::{Span, Spanned};
use rtc_types::ir::FunctionKind;

use super::Linker;
use crate::Problem;
use crate::names::binding;
use crate::unit::Key;

/// The module with what makes the server functions.
const HTTP: &str = "rt:http/";

/// What the program takes of the library.
struct Taken {
    /// The unit of the program.
    unit: usize,
    span: Span,
    /// The name of what it takes, or of the server function that it makes there.
    name: String,
    is_function: bool,
}

/// A server function that a statement of the program makes.
struct Made {
    name: String,
    /// The variable of what makes it.
    by: u32,
    span: Span,
}

/// What is left to read of the program.
#[derive(Default)]
struct Walk {
    items: Vec<(usize, usize)>,
    seen: HashSet<(usize, usize)>,
    units: HashSet<usize>,
    found: Vec<Taken>,
}

impl Linker<'_, '_> {
    /// Gives the problems of the modules of the library to what the program takes of them for the islands `roots`: one
    /// for each import and for each server function.
    pub(super) fn blame(&mut self, roots: &[Option<u32>]) {
        if !self.loader.problems.iter().any(|problem| self.loader.is_of_library(problem.file)) {
            return;
        }
        let all = std::mem::take(&mut self.loader.problems);
        let (inside, own): (Vec<_>, Vec<_>) = all.into_iter().partition(|one| self.loader.is_of_library(one.file));
        self.note_broken(&inside);
        let mut taken = self.taken(roots);
        taken.sort_by_key(|one| (one.unit, one.span.lo));
        self.loader.problems = own;
        if taken.is_empty() {
            // Nothing of the program says more than they do.
            self.loader.problems.extend(inside);
        }
        for Taken { unit, span, name, is_function } in taken {
            let unit = &self.units[unit];
            if is_function {
                self.loader.refuse_function(unit, &name, span);
            } else {
                self.loader.only_on_server(unit, &name, span);
            }
        }
    }

    /// Notes the statements with the `problems` that the emitter found.
    fn note_broken(&mut self, problems: &[Problem]) {
        for Problem { file, span, .. } in problems {
            let Some(unit) = self.by_key.get(&Key::Program(*file)).copied() else { continue };
            let items = self.units[unit].items.iter().enumerate();
            let inside = items.filter(|(_, item)| item.place.lo <= span.lo && span.hi <= item.place.hi);
            self.broken.extend(inside.map(|(item, _)| (unit, item)));
        }
    }

    /// What the program takes of the library and the browser cannot have, from `roots` on.
    fn taken(&self, roots: &[Option<u32>]) -> Vec<Taken> {
        let mut walk = Walk::default();
        walk.items.extend(roots.iter().flatten().filter_map(|number| self.owner(*number)));
        while let Some((unit, item)) = walk.items.pop() {
            if !walk.seen.insert((unit, item)) {
                continue;
            }
            self.enter(unit, &mut walk);
            walk.items.extend(self.members_of(unit, item).into_iter().map(|member| (unit, member)));
            if let Some(made) = self.server_function(unit, item) {
                // What it does runs only on the server, so the browser needs nothing of it.
                let Made { name, span, .. } = made;
                walk.found.push(Taken { unit, span, name, is_function: true });
                continue;
            }
            self.follow_uses((unit, item), &mut walk);
        }
        walk.found
    }

    /// Reads what runs with the module `unit` of the program.
    fn enter(&self, unit: usize, walk: &mut Walk) {
        let Key::Program(file) = self.units[unit].key else { return };
        if !walk.units.insert(unit) {
            return;
        }
        let items = self.units[unit].items.iter().enumerate();
        walk.items.extend(items.filter(|(_, item)| item.has_effect).map(|(item, _)| (unit, item)));
        let Some(module) = self.loader.program.module(file) else { return };
        for (span, of) in &module.run_imports {
            let Some(other) = self.by_key.get(&self.loader.key_of(*of)).copied() else { continue };
            if !self.loader.is_of_library(*of) {
                self.enter(other, walk);
            } else if self.is_broken(Vec::new(), vec![other]) {
                let name = self.loader.name_of(*of).to_owned();
                walk.found.push(Taken { unit, span: *span, name, is_function: false });
            }
        }
    }

    /// Follows what the statement `item` of `unit` names and loads.
    fn follow_uses(&self, (unit, item): (usize, usize), walk: &mut Walk) {
        let of = &self.units[unit];
        let named = of.items[item].uses.iter().map(|used| (*used, of.import_places.get(used).copied()));
        let loads = of.items[item].loads.iter();
        let loaded = loads.filter_map(|(file, span)| Some((self.loaded(*file)?, Some(*span))));
        for (number, span) in named.chain(loaded) {
            let Some(owner) = self.owner(number) else { continue };
            match self.units[owner.0].key {
                Key::Program(file) if self.loader.is_of_library(file) => {}
                Key::Program(_) => {
                    walk.items.push(owner);
                    continue;
                }
                Key::Runtime(_) => continue,
            }
            let span = span.unwrap_or(of.items[item].place);
            let is_known = walk.found.iter().any(|one| one.unit == unit && one.span == span);
            if !is_known && self.is_broken(vec![number], Vec::new()) {
                let name = self.loader.name_at(unit_file(&of.key), span).map(str::to_owned);
                let name = name.unwrap_or_else(|| self.name_of(self.target(number)));
                walk.found.push(Taken { unit, span, name, is_function: false });
            }
        }
    }

    /// The statement that declares `number`, with its imports followed.
    fn owner(&self, number: u32) -> Option<(usize, usize)> {
        self.owners.get(&self.target(number)).copied()
    }

    /// Whether the variables `numbers`, or the modules `units`, lead to what the browser cannot have.
    fn is_broken(&self, numbers: Vec<u32>, units: Vec<usize>) -> bool {
        !self.closure(numbers, units).is_disjoint(&self.broken)
    }

    /// The server function that the statement `item` of `unit` makes, as in `const like = action(…)`.
    fn server_function(&self, unit: usize, item: usize) -> Option<Made> {
        let Stmt::Decl(Decl::Var(var)) = &self.units[unit].items[item].stmt else { return None };
        var.decls.iter().find_map(|declarator| {
            let (Pat::Ident(name), Some(Expr::Call(call))) = (&declarator.name, declarator.init.as_deref()) else {
                return None;
            };
            let Callee::Expr(callee) = &call.callee else { return None };
            let Expr::Ident(by) = callee.as_ref() else { return None };
            let made = Made { name: name.id.sym.to_string(), by: binding(by), span: call.span() };
            self.makes_functions(made.by).then_some(made)
        })
    }

    /// Whether `number` is one of the functions of `rt:http` that make server functions.
    fn makes_functions(&self, number: u32) -> bool {
        let Some((unit, _)) = self.owner(number) else { return false };
        let Key::Program(file) = self.units[unit].key else { return false };
        let name = self.name_of(self.target(number));
        self.loader.name_of(file).starts_with(HTTP) && FunctionKind::ALL.iter().any(|kind| kind.name() == name)
    }
}

/// The file of the program that `key` is.
fn unit_file(key: &Key) -> Option<usize> {
    match key {
        Key::Program(file) => Some(*file),
        Key::Runtime(_) => None,
    }
}
