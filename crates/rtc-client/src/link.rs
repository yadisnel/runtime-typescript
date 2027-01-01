//! Joins the modules that the islands reach: finds what each imported name is, leaves out what nothing uses, and says
//! which modules of the browser there are and what each one takes from the others.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rtc_swc::ast::{Ident, Stmt};
use rtc_swc::common::Span;
use rtc_syntax::order::Order;

use crate::names::{self, binding};
use crate::unit::{Item, Key, Loader, Source, Unit, loads};
use crate::{Wanted, members, tree};

mod blame;

/// A module of the browser: one of the program, those that import each other in a circle, or the runtime.
#[derive(Debug, Default)]
pub(crate) struct Chunk {
    /// The module that gives it its name, none for the runtime.
    pub file: Option<usize>,
    pub stmts: Vec<Stmt>,
    /// The files of the program that it has, each with its first statement.
    pub files: Vec<(usize, usize)>,
    /// The variables that it takes from each other chunk, by its index: all of them are before this one.
    pub imports: BTreeMap<usize, BTreeSet<u32>>,
    /// The chunks of `imports` in the order in which they run.
    pub before: Vec<usize>,
    /// The chunks that its code loads with `import()`, which may be any of them.
    pub loads: BTreeSet<usize>,
    /// The variables that others take, each with the name that it has for them.
    pub exports: BTreeMap<u32, String>,
}

/// What the browser gets.
#[derive(Debug, Default)]
pub(crate) struct Linked {
    pub chunks: Vec<Chunk>,
    /// The chunk of each thing wanted and its name there, in the order of the list; none when nothing has that name.
    pub wanted: Vec<Option<(usize, String)>>,
    /// The variable of each one.
    pub found: Vec<Option<u32>>,
}

/// What the islands reach of the program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Live {
    /// The files that run in the browser.
    pub files: BTreeSet<usize>,
    /// The names that the browser gets, each with its file and the place where it is declared.
    pub names: HashSet<(usize, Span)>,
}

/// Reads a file of `std/`.
pub(crate) type Runtime<'a> = dyn Fn(&str) -> Option<rtc_swc::ast::Module> + 'a;

pub(crate) struct Linker<'p, 'r> {
    pub loader: Loader<'p>,
    runtime: &'r Runtime<'r>,
    units: Vec<Unit>,
    by_key: HashMap<Key, usize>,
    /// The statement that declares each variable: the index of its unit and its own.
    owners: HashMap<u32, (usize, usize)>,
    /// What each imported variable is.
    same: HashMap<u32, u32>,
    /// The object with the exports of a whole module.
    wholes: HashMap<usize, u32>,
    /// The variable of each global of the browser that the program imports, by its name, and the name of each one.
    globals: HashMap<String, u32>,
    global_names: HashMap<u32, String>,
    pending: Vec<u32>,
    /// The statements that need what the browser does not have, each with its unit.
    broken: HashSet<(usize, usize)>,
}

impl<'p, 'r> Linker<'p, 'r> {
    pub fn new(loader: Loader<'p>, runtime: &'r Runtime<'r>) -> Self {
        Self {
            loader,
            runtime,
            units: Vec::new(),
            by_key: HashMap::new(),
            owners: HashMap::new(),
            same: HashMap::new(),
            wholes: HashMap::new(),
            globals: HashMap::new(),
            global_names: HashMap::new(),
            pending: Vec::new(),
            broken: HashSet::new(),
        }
    }

    /// The modules with what `wanted` needs, each an export by its module and its name, and with what the modules
    /// `run` do. Those of `whole`, which are of the runtime, are there with all that they export.
    pub fn link(&mut self, wanted: &[Wanted], run: &[Key], whole: &[Key]) -> Linked {
        for key in run {
            if let Some(unit) = self.unit(key) {
                self.enliven(unit);
            }
        }
        let kept = whole.iter().flat_map(|key| self.exports_of(key)).collect::<Vec<_>>();
        self.pending.extend(kept.iter().map(|(_, number)| number));
        let found: Vec<Option<u32>> = wanted.iter().map(|one| self.wanted(one)).collect();
        self.pending.extend(found.iter().flatten());
        while let Some(needed) = self.pending.pop() {
            self.need(needed);
        }
        self.blame(&found);
        Linked { found: found.clone(), ..self.chunks(&found, wanted, &kept) }
    }

    /// What the module of `key` exports, in the order of the names.
    fn exports_of(&mut self, key: &Key) -> Vec<(String, u32)> {
        let Some(unit) = self.unit(key) else { return Vec::new() };
        let mut names: Vec<String> = self.units[unit].exports.keys().cloned().collect();
        names.sort_unstable();
        names.into_iter().filter_map(|name| self.export(key, &name).map(|number| (name, number))).collect()
    }

    /// The variable of what the browser loads by its name: an island takes its props as they come in the page.
    fn wanted(&mut self, wanted: &Wanted) -> Option<u32> {
        if self.loader.is_of_server(wanted.file) {
            self.loader.refuse_wanted(wanted.file, &wanted.export);
            return None;
        }
        let key = Key::Program(wanted.file);
        let component = self.export(&key, &wanted.export)?;
        let Some(expr) = wanted.props.and_then(|props| self.loader.reader(props)) else { return Some(component) };
        let unit = self.unit(&key)?;
        let (number, item) = self.loader.with_reader(&wanted.export, component, expr, &mut self.units[unit]);
        self.owners.insert(number, (unit, self.units[unit].items.len()));
        self.units[unit].items.push(item);
        Some(number)
    }

    /// The index of the unit of `key`, which is read the first time.
    fn unit(&mut self, key: &Key) -> Option<usize> {
        if let Some(index) = self.by_key.get(key) {
            return Some(*index);
        }
        let unit = match key {
            Key::Program(file) => self.loader.of_program(*file),
            Key::Runtime(path) => {
                let ast = (self.runtime)(path)?;
                self.loader.of_runtime(path, ast)
            }
        };
        let index = self.units.len();
        for (at, item) in unit.items.iter().enumerate() {
            self.owners.extend(item.declares.iter().map(|number| (*number, (index, at))));
        }
        self.by_key.insert(key.clone(), index);
        self.units.push(unit);
        Some(index)
    }

    /// The variable that the module of `key` exports as `name`.
    fn export(&mut self, key: &Key, name: &str) -> Option<u32> {
        self.export_in(key, name, &mut HashSet::new())
    }

    fn export_in(&mut self, key: &Key, name: &str, seen: &mut HashSet<Key>) -> Option<u32> {
        if !seen.insert(key.clone()) {
            return None;
        }
        let unit = self.unit(key)?;
        if let Some(source) = self.units[unit].exports.get(name).cloned() {
            return self.variable(&source);
        }
        let stars = self.units[unit].stars.clone();
        stars.iter().find_map(|star| self.export_in(star, name, seen))
    }

    /// The variable that `source` is.
    fn variable(&mut self, source: &Source) -> Option<u32> {
        match source {
            Source::Own(number) => Some(*number),
            Source::Export(key, name) => self.export(key, name),
            Source::Declared(file, place) => self.declared(*file, *place),
            Source::Whole(key) => {
                let unit = self.unit(key)?;
                Some(self.whole(unit))
            }
            Source::Global(name) => Some(self.global(name)),
        }
    }

    /// The variable of a global of the browser, which no module declares.
    fn global(&mut self, name: &str) -> u32 {
        if let Some(number) = self.globals.get(name) {
            return *number;
        }
        let number = self.loader.numbering.next().binding();
        self.globals.insert(name.to_owned(), number);
        self.global_names.insert(number, name.to_owned());
        number
    }

    fn declared(&mut self, file: usize, place: Span) -> Option<u32> {
        let unit = self.unit(&Key::Program(file))?;
        let unit = &self.units[unit];
        // An expression that is the default export has no name, so it has no place either.
        unit.places.get(&place).copied().or_else(|| match unit.exports.get("default") {
            Some(Source::Own(number)) => Some(*number),
            _ => None,
        })
    }

    /// The object of all that a module exports, whose properties read its variables.
    fn whole(&mut self, unit: usize) -> u32 {
        if let Some(number) = self.wholes.get(&unit) {
            return *number;
        }
        let ctxt = self.loader.numbering.next();
        self.wholes.insert(unit, ctxt.binding());
        let mut exports: Vec<(String, Source)> = self.units[unit].exports.clone().into_iter().collect();
        exports.sort_by(|a, b| a.0.cmp(&b.0));
        let props = exports.into_iter().filter_map(|(name, source)| {
            let number = self.variable(&source)?;
            let read = Ident { ctxt: rtc_swc::common::SyntaxContext::of_binding(number), ..tree::ident(&name) };
            Some(tree::getter(&name, rtc_swc::ast::Expr::Ident(read)))
        });
        let object = tree::object(props.collect());
        let name = Ident { ctxt, ..tree::ident("space") };
        let item = Item::new(tree::declared(vec![(name, object)]));
        self.owners.insert(ctxt.binding(), (unit, self.units[unit].items.len()));
        self.units[unit].items.push(item);
        ctxt.binding()
    }

    /// The variable that `number` is, with its imports followed.
    fn target(&self, mut number: u32) -> u32 {
        while let Some(same) = self.same.get(&number) {
            number = *same;
        }
        number
    }

    fn need(&mut self, number: u32) {
        let Some((unit, item)) = self.owners.get(&self.target(number)).copied() else { return };
        self.enliven(unit);
        self.need_item(unit, item);
    }

    /// Runs what a module does when something needs it.
    fn enliven(&mut self, unit: usize) {
        if std::mem::replace(&mut self.units[unit].is_live, true) {
            return;
        }
        for item in 0..self.units[unit].items.len() {
            if self.units[unit].items[item].has_effect {
                self.need_item(unit, item);
            }
        }
        if let Key::Program(file) = self.units[unit].key {
            for (of, span) in std::mem::take(&mut self.units[unit].refused) {
                self.loader.refuse(file, (None, of), span);
            }
        }
        for key in self.units[unit].bare.clone() {
            if let Some(other) = self.unit(&key) {
                self.enliven(other);
            }
        }
    }

    fn need_item(&mut self, unit: usize, item: usize) {
        if std::mem::replace(&mut self.units[unit].items[item].is_live, true) {
            return;
        }
        for member in self.members_of(unit, item) {
            self.need_item(unit, member);
        }
        for used in self.units[unit].items[item].uses.clone() {
            self.check_members(unit, item, used);
            if let Some(source) = self.units[unit].imports.get(&used).cloned()
                && !self.same.contains_key(&used)
            {
                if let Some(number) = self.variable(&source) {
                    self.same.insert(used, number);
                } else {
                    self.loader.not_there(&self.units[unit], used, &source);
                    self.broken.insert((unit, item));
                }
            }
            self.pending.push(used);
        }
        for (file, span) in self.units[unit].items[item].loads.clone() {
            self.load(unit, (file, span));
        }
    }

    /// Asks for all that the module `file` exports, which `unit` loads with the `import()` at `span`.
    fn load(&mut self, unit: usize, (file, span): (usize, Span)) {
        if self.loader.is_of_server(file) {
            if let Key::Program(from) = self.units[unit].key {
                self.loader.refuse(from, (None, file), span);
            }
            return;
        }
        let key = self.loader.key_of(file);
        if let Some(loaded) = self.unit(&key) {
            let object = self.whole(loaded);
            self.pending.push(object);
        }
    }

    /// The variable with the object of the module `file`, when something loads it.
    fn loaded(&self, file: usize) -> Option<u32> {
        self.wholes.get(self.by_key.get(&self.loader.key_of(file))?).copied()
    }

    /// The statements that give the members of what the statement `item` of `unit` declares.
    fn members_of(&self, unit: usize, item: usize) -> Vec<usize> {
        let items = &self.units[unit].items;
        let gives = |other: &Item| other.member_of.is_some_and(|function| items[item].declares.contains(&function));
        items.iter().enumerate().filter(|(_, other)| gives(other)).map(|(at, _)| at).collect()
    }

    /// Reports what a statement reads of the namespace `number` and the browser does not have.
    fn check_members(&mut self, unit: usize, item: usize, number: u32) {
        let Some(Source::Whole(key @ Key::Runtime(_))) = self.units[unit].imports.get(&number).cloned() else {
            return;
        };
        for (name, span) in members::read(&self.units[unit].items[item].stmt, number) {
            if self.export(&key, &name).is_none() {
                self.loader.only_on_server(&self.units[unit], &name, span);
                self.broken.insert((unit, item));
            }
        }
    }

    /// The declarations of the program that the variable `number` needs, with those that its modules run.
    pub fn reach(&self, number: Option<u32>) -> Vec<(usize, Span)> {
        let place = |(unit, item): (usize, usize)| match self.units[unit].key {
            Key::Program(file) => Some((file, self.units[unit].items[item].place)),
            Key::Runtime(_) => None,
        };
        self.closure(number.into_iter().collect(), Vec::new()).into_iter().filter_map(place).collect()
    }

    /// The statements that the variables `pending` need, and those that run with the units `entered`.
    fn closure(&self, mut pending: Vec<u32>, mut entered: Vec<usize>) -> HashSet<(usize, usize)> {
        let mut units = HashSet::new();
        let mut items = HashSet::new();
        loop {
            let mut found = Vec::new();
            if let Some(next) = pending.pop() {
                let Some((unit, item)) = self.owners.get(&self.target(next)).copied() else { continue };
                found.push((unit, item));
                found.extend(self.members_of(unit, item).into_iter().map(|member| (unit, member)));
                entered.push(unit);
            } else if entered.is_empty() {
                return items;
            }
            while let Some(unit) = entered.pop() {
                if units.insert(unit) {
                    let all = self.units[unit].items.iter().enumerate();
                    found.extend(all.filter(|(_, item)| item.has_effect).map(|(at, _)| (unit, at)));
                    entered.extend(self.run_by(unit));
                }
            }
            for (unit, item) in found {
                if items.insert((unit, item)) {
                    let item = &self.units[unit].items[item];
                    pending.extend(&item.uses);
                    pending.extend(item.loads.iter().filter_map(|(file, _)| self.loaded(*file)));
                }
            }
        }
    }

    /// What the browser gets of the program.
    pub fn live(&self) -> Live {
        let mut live = Live::default();
        for unit in self.units.iter().filter(|unit| unit.is_live) {
            let Key::Program(file) = unit.key else { continue };
            if self.loader.is_of_server(file) {
                continue;
            }
            live.files.insert(file);
            let used: HashSet<u32> =
                unit.items.iter().filter(|item| item.is_live).flat_map(|item| item.declares.clone()).collect();
            let places = unit.places.iter().filter(|(_, number)| used.contains(number));
            live.names.extend(places.map(|(place, _)| (file, *place)));
        }
        live
    }

    /// The units that `unit` runs without taking anything of them: those that it imports for what they do or, when one of
    /// them does nothing, those that this one imports.
    fn run_by(&self, unit: usize) -> Vec<usize> {
        let mut seen = HashSet::from([unit]);
        let mut found = Vec::new();
        let mut pending = vec![unit];
        while let Some(next) = pending.pop() {
            for other in self.units[next].bare.iter().filter_map(|key| self.by_key.get(key).copied()) {
                if !seen.insert(other) {
                    continue;
                }
                if self.has_code(other) {
                    found.push(other);
                } else {
                    pending.push(other);
                }
            }
        }
        found
    }

    /// Whether the browser gets a statement of `unit`.
    fn has_code(&self, unit: usize) -> bool {
        self.units[unit].is_live && self.units[unit].items.iter().any(|item| item.is_live)
    }

    /// The units that `unit` runs and those that its live statements use, in the order in which they name them.
    fn dependencies(&self, unit: usize) -> Vec<usize> {
        let live = self.units[unit].items.iter().filter(|item| item.is_live);
        let used = live.flat_map(|item| &item.uses).filter_map(|used| self.owners.get(&self.target(*used)));
        let mut seen = HashSet::from([unit]);
        let run = self.run_by(unit).into_iter();
        run.chain(used.map(|(unit, _)| *unit)).filter(|unit| seen.insert(*unit)).collect()
    }

    /// The live units, each after the ones that it uses.
    fn order(&self) -> Vec<usize> {
        let mut order = Vec::new();
        let mut seen = HashSet::new();
        // The program says in which order its modules run.
        let place = |unit: &usize| match &self.units[*unit].key {
            Key::Program(file) => self.loader.program.modules.iter().position(|module| module.file == *file),
            Key::Runtime(_) => None,
        };
        let mut all: Vec<usize> = (0..self.units.len()).filter(|unit| self.has_code(*unit)).collect();
        all.sort_by_key(place);
        for unit in all {
            if place(&unit).is_some() {
                order.push(unit);
            } else {
                self.after_its_own(unit, &mut seen, &mut order);
            }
        }
        order
    }

    fn after_its_own(&self, unit: usize, seen: &mut HashSet<usize>, order: &mut Vec<usize>) {
        if seen.insert(unit) {
            self.dependencies(unit).into_iter().for_each(|other| self.after_its_own(other, seen, order));
            order.push(unit);
        }
    }

    /// The units that `unit` reaches.
    fn reached(&self, unit: usize) -> HashSet<usize> {
        let mut reached = HashSet::new();
        let mut pending = self.dependencies(unit);
        while let Some(next) = pending.pop() {
            if reached.insert(next) {
                pending.extend(self.dependencies(next));
            }
        }
        reached
    }

    fn chunks(&mut self, found: &[Option<u32>], wanted: &[Wanted], kept: &[(String, u32)]) -> Linked {
        let order = self.order();
        let reached: HashMap<usize, HashSet<usize>> = order.iter().map(|unit| (*unit, self.reached(*unit))).collect();
        let mut chunks: Vec<Vec<usize>> = Vec::new();
        for unit in &order {
            let is_runtime = |unit: usize| matches!(self.units[unit].key, Key::Runtime(_));
            let same = chunks.iter_mut().find(|chunk| {
                let other = chunk[0];
                is_runtime(*unit) && is_runtime(other)
                    || reached[unit].contains(&other) && reached[&other].contains(unit)
            });
            match same {
                Some(chunk) => chunk.push(*unit),
                None => chunks.push(vec![*unit]),
            }
        }
        // A circle may reach a module that comes after its first one.
        let mut sorted: Vec<Vec<usize>> = Vec::new();
        while !chunks.is_empty() {
            let is_ready = |chunk: &Vec<usize>| {
                let waits = |other: &Vec<usize>| other != chunk && reached[&chunk[0]].contains(&other[0]);
                !chunks.iter().any(waits)
            };
            let next = chunks.iter().position(is_ready).unwrap_or(0);
            sorted.push(chunks.remove(next));
        }
        let of_unit: HashMap<usize, usize> =
            sorted.iter().enumerate().flat_map(|(at, units)| units.iter().map(move |unit| (*unit, at))).collect();
        let mut out: Vec<Chunk> = sorted.iter().map(|units| self.chunk(units, &of_unit)).collect();
        // These come first, so that their names do not depend on what the islands take.
        for (name, number) in kept {
            let number = self.target(*number);
            if let Some((unit, _)) = self.owners.get(&number) {
                exported(&mut out[of_unit[unit]], number, name);
            }
        }
        let mut linked = Linked::default();
        for (number, Wanted { export: name, .. }) in found.iter().zip(wanted) {
            let of = number.map(|number| self.target(number));
            let of = of.and_then(|number| Some((number, of_unit[&self.owners.get(&number)?.0])));
            linked.wanted.push(of.map(|(number, chunk)| (chunk, exported(&mut out[chunk], number, name))));
        }
        for at in 0..out.len() {
            for (from, numbers) in out[at].imports.clone() {
                for number in numbers {
                    let name = self.name_of(number);
                    exported(&mut out[from], number, &name);
                }
            }
        }
        self.name_loads(&mut out, &of_unit);
        linked.chunks = out;
        linked
    }

    /// Writes in each `import()` of `chunks` the chunk that it loads and the name of the object that it takes there.
    fn name_loads(&mut self, chunks: &mut [Chunk], of_unit: &HashMap<usize, usize>) {
        for at in 0..chunks.len() {
            let stmts = std::mem::take(&mut chunks[at].stmts);
            let stmts = loads::linked(stmts, &mut |file| {
                let object = self.loaded(file)?;
                let to = *of_unit.get(&self.owners.get(&object)?.0)?;
                chunks[at].loads.insert(to);
                Some((to, exported(&mut chunks[to], object, "module"), self.loader.numbering.next()))
            });
            chunks[at].stmts = stmts;
        }
    }

    /// The name that the variable `number` has where it is declared.
    fn name_of(&self, number: u32) -> String {
        let declared = self.owners.get(&number).map(|(unit, item)| &self.units[*unit].items[*item].stmt);
        let Some(Stmt::Decl(decl)) = declared else { return String::new() };
        let mut all = Vec::new();
        names::of_decl(decl, &mut all);
        let name = all.iter().find(|name| binding(name) == number).map(|name| name.sym.to_string());
        name.unwrap_or_default().trim_start_matches('@').to_owned()
    }

    fn chunk(&mut self, units: &[usize], of_unit: &HashMap<usize, usize>) -> Chunk {
        let at = of_unit[&units[0]];
        let file = match &self.units[units[0]].key {
            Key::Program(file) => Some(*file),
            Key::Runtime(_) => None,
        };
        let mut chunk = Chunk { file, ..Chunk::default() };
        for unit in units {
            // One that gives no name is imported all the same.
            for other in self.run_by(*unit).iter().map(|other| of_unit[other]).filter(|other| *other != at) {
                chunk.imports.entry(other).or_default();
            }
            if let Key::Program(file) = self.units[*unit].key {
                chunk.files.push((file, chunk.stmts.len()));
            }
            for item in std::mem::take(&mut self.units[*unit].items) {
                // The names of what was taken are still asked for.
                let mut stmt = item.stmt.clone();
                let is_live = item.is_live;
                self.units[*unit].items.push(item);
                if !is_live {
                    continue;
                }
                names::each_of(&mut stmt, &mut |name| {
                    let number = self.target(binding(name));
                    if let Some(global) = self.global_names.get(&number) {
                        (name.sym, name.ctxt) = (global.as_str().into(), rtc_swc::common::SyntaxContext::default());
                        return;
                    }
                    name.ctxt = rtc_swc::common::SyntaxContext::of_binding(number);
                    let owner = self.owners.get(&number).map(|(unit, _)| of_unit[unit]);
                    if let Some(from) = owner.filter(|from| *from != at) {
                        chunk.imports.entry(from).or_default().insert(number);
                    } else if owner.is_none() && self.loader.is_import(number) {
                        // What the browser itself has, which `dom.ts` declares.
                        name.ctxt = rtc_swc::common::SyntaxContext::default();
                    }
                });
                chunk.stmts.push(stmt);
            }
        }
        chunk.before = self.before(units, of_unit, &chunk.imports);
        chunk
    }

    /// The chunks of `imports`, which those of `units` take, in the order in which the modules of the program run: two
    /// that load others may ask for the same ones in another order. The runtime and what else no module names go first.
    fn before(
        &self,
        units: &[usize],
        of_unit: &HashMap<usize, usize>,
        imports: &BTreeMap<usize, BTreeSet<u32>>,
    ) -> Vec<usize> {
        let program = self.loader.program;
        let after = |file: usize| program.module(file).map(|module| module.runs_after.clone()).unwrap_or_default();
        let mut order = Order::default();
        for unit in units {
            if let Key::Program(file) = self.units[*unit].key {
                order.add(file, &after);
            }
        }
        let chunk_of = |file: &usize| of_unit.get(self.by_key.get(&self.loader.key_of(*file))?).copied();
        let mut seen = HashSet::new();
        let named = order.modules().iter().filter_map(chunk_of);
        let named: Vec<usize> = named.filter(|chunk| imports.contains_key(chunk) && seen.insert(*chunk)).collect();
        imports.keys().copied().filter(|chunk| !named.contains(chunk)).chain(named.iter().copied()).collect()
    }
}

/// The name that the variable `number` has for the other modules: `name`, or one like it that no other has.
fn exported(chunk: &mut Chunk, number: u32, name: &str) -> String {
    if let Some(known) = chunk.exports.get(&number) {
        return known.clone();
    }
    let is_taken = |name: &str| chunk.exports.values().any(|taken| taken == name);
    let others = (1..).map(|n: u32| format!("{name}{n}"));
    let free = [name.to_owned()].into_iter().chain(others).find(|name| !is_taken(name)).unwrap_or_default();
    chunk.exports.insert(number, free.clone());
    free
}
