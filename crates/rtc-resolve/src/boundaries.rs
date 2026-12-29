//! The boundaries of the packages (059 FR-013, FR-014): the layers of each one with what they may import, the rules
//! between the packages of a workspace, and the packages that import each other. They are checked on the module graph.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::codes;
use crate::glob::matches;
use crate::graph::{Edge, Graph, GraphModule};
use crate::rules::Root;

/// A layer of a package: a name for the files of a pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// Its name.
    pub name: String,
    /// The pattern of its files, from the folder of the package.
    pub path: String,
}

/// What a rule says of the imports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum List {
    /// Only these.
    Allow(Vec<String>),
    /// None of these.
    Deny(Vec<String>),
}

/// A rule: who, and what they may import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    /// The pattern of the layers or of the packages that it is for.
    pub from: String,
    /// What it says.
    pub list: List,
    /// Where it is: `modules/catalog/rt.toml:12`.
    pub place: String,
}

/// What a package says of itself.
#[derive(Clone, Debug, Default)]
pub struct Package {
    /// Its name.
    pub name: String,
    /// Its path from the root of the workspace; nothing outside of one.
    pub path: Option<String>,
    /// Its layers; a file is of the first one that takes it.
    pub layers: Vec<Layer>,
    /// The rules of its layers.
    pub rules: Vec<Rule>,
}

/// The boundaries of a build.
#[derive(Clone, Debug, Default)]
pub struct Boundaries {
    /// The packages whose modules are checked.
    pub packages: BTreeMap<Root, Package>,
    /// The rules between the packages of the workspace.
    pub rules: Vec<Rule>,
    /// Whether the packages of the workspace may import each other.
    pub allows_cycles: bool,
}

/// An import that crosses a boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    /// A code of [`codes`].
    pub code: &'static str,
    /// What is wrong.
    pub message: String,
    /// The rule, or the other imports of a cycle.
    pub notes: Vec<String>,
    /// The module, by its place in the graph.
    pub index: usize,
    /// The first byte of the specifier.
    pub start: u32,
    /// The byte after it.
    pub end: u32,
}

impl List {
    /// The patterns, for a message.
    fn text(patterns: &[String]) -> String {
        patterns.iter().map(|pattern| format!("`{pattern}`")).collect::<Vec<_>>().join(", ")
    }

    /// Whether something with these names may be imported.
    fn takes(&self, names: &[&str]) -> bool {
        let has = |patterns: &[String]| patterns.iter().any(|p| names.iter().any(|name| matches(p, name)));
        match self {
            Self::Allow(patterns) => has(patterns),
            Self::Deny(patterns) => !has(patterns),
        }
    }
}

impl Rule {
    /// Its place and what it says, for a message.
    #[must_use]
    pub fn note(&self) -> String {
        let Self { from, list, place } = self;
        match list {
            List::Allow(patterns) if patterns.is_empty() => format!("{place}: `{from}` may import nothing"),
            List::Allow(patterns) => format!("{place}: `{from}` may import only {}", List::text(patterns)),
            List::Deny(patterns) => format!("{place}: `{from}` may not import {}", List::text(patterns)),
        }
    }
}

impl Package {
    /// The layer of a file, by its path in the package.
    #[must_use]
    pub fn layer(&self, path: &str) -> Option<&Layer> {
        self.layers.iter().find(|layer| matches(&layer.path, path))
    }
}

/// The module of rt or the crate of a specifier, without the submodule.
fn scheme(specifier: &str) -> Option<&str> {
    let is_scheme = ["rt:", "rtx:", "crate:"].iter().any(|scheme| specifier.starts_with(scheme));
    is_scheme.then(|| specifier.split_once('/').map_or(specifier, |(module, _)| module))
}

/// An import of a module that is checked.
struct Import<'g> {
    from: &'g Package,
    module: &'g GraphModule,
    index: usize,
    edge: &'g Edge,
    /// What it leads to; nothing for a module of rt or a crate.
    to: Option<(&'g GraphModule, Option<&'g Package>)>,
}

/// The imports that resolved, of the packages with something to check.
fn imports<'g>(graph: &'g Graph, boundaries: &'g Boundaries) -> impl Iterator<Item = Import<'g>> {
    graph.modules.iter().enumerate().flat_map(move |(index, module)| {
        let from = boundaries.packages.get(&module.root);
        module.imports.iter().filter_map(move |edge| {
            let target = &graph.modules[edge.target?];
            let to = scheme(&edge.specifier).is_none().then(|| (target, boundaries.packages.get(&target.root)));
            Some(Import { from: from?, module, index, edge, to })
        })
    })
}

impl Import<'_> {
    fn is_inside(&self) -> bool {
        self.to.is_some_and(|(target, _)| target.root == self.module.root)
    }

    /// The names that a pattern may have for what it imports, the one for a message first.
    fn names(&self) -> Vec<&str> {
        let specifier = self.edge.specifier.as_str();
        let Some((target, package)) = self.to else {
            return vec![specifier, scheme(specifier).unwrap_or(specifier)];
        };
        if self.is_inside() {
            return vec![self.from.layer(&target.path).map_or(target.path.as_str(), |layer| &layer.name)];
        }
        let name = match &target.root {
            Root::Dependency(name) => name.as_str(),
            Root::Project | Root::Std => package.map_or("", |package| &package.name),
        };
        let path = package.and_then(|package| package.path.as_deref());
        [Some(name), Some(specifier), path].into_iter().flatten().collect()
    }

    fn violation(&self, who: &str, rule: &Rule) -> Violation {
        Violation {
            code: codes::BOUNDARY,
            message: format!("`{who}` may not import `{}`", self.names()[0]),
            notes: vec![rule.note()],
            index: self.index,
            start: self.edge.start,
            end: self.edge.end,
        }
    }

    /// The place of the import, for a note.
    fn place(&self) -> String {
        let before = self.module.text().get(..self.edge.start as usize).unwrap_or_default();
        let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
        match &self.from.path {
            Some(path) if path != "." => format!("{path}/{}:{line}", self.module.path),
            _ => format!("{}:{line}", self.module.path),
        }
    }
}

/// The imports against the rules, by the order of the modules.
fn against_rules(graph: &Graph, boundaries: &Boundaries) -> Vec<Violation> {
    let mut found = Vec::new();
    for import in imports(graph, boundaries) {
        let names = import.names();
        if let Some(layer) = import.from.layer(&import.module.path) {
            let own = import.from.rules.iter().filter(|rule| matches(&rule.from, &layer.name));
            let broken = own.filter(|rule| !rule.list.takes(&names));
            found.extend(broken.map(|rule| import.violation(&layer.name, rule)));
        }
        let Some(path) = import.from.path.as_deref().filter(|_| !import.is_inside()) else { continue };
        let is_for = |rule: &&Rule| matches(&rule.from, &import.from.name) || matches(&rule.from, path);
        let broken = boundaries.rules.iter().filter(is_for).filter(|rule| !rule.list.takes(&names));
        found.extend(broken.map(|rule| import.violation(&import.from.name, rule)));
    }
    found
}

/// The packages that lead from one back to itself, the shortest way.
fn way_back<'g>(edges: &BTreeMap<(&'g str, &'g str), Import<'g>>, start: &'g str) -> Option<Vec<&'g str>> {
    let mut before: BTreeMap<&str, &str> = BTreeMap::new();
    let mut pending = VecDeque::from([start]);
    while let Some(at) = pending.pop_front() {
        for (_, to) in edges.keys().filter(|(from, _)| *from == at) {
            if *to == start {
                let mut way = vec![at];
                while let Some(previous) = way.last().and_then(|last| before.get(last)) {
                    way.push(previous);
                }
                way.reverse();
                return Some(way);
            }
            if !before.contains_key(to) {
                before.insert(to, at);
                pending.push_back(to);
            }
        }
    }
    None
}

/// The packages of the workspace that import each other, each group once.
fn cycles(graph: &Graph, boundaries: &Boundaries) -> Vec<Violation> {
    let mut edges: BTreeMap<(&str, &str), Import<'_>> = BTreeMap::new();
    for import in imports(graph, boundaries) {
        let other = import.to.and_then(|(_, package)| package).filter(|_| !import.is_inside());
        if let Some(to) = other.filter(|to| to.path.is_some() && import.from.path.is_some()) {
            edges.entry((&import.from.name, &to.name)).or_insert(import);
        }
    }
    let starts: BTreeSet<&str> = edges.keys().map(|(from, _)| *from).collect();
    let mut told: BTreeSet<&str> = BTreeSet::new();
    let mut found = Vec::new();
    for start in starts {
        let Some(way) = way_back(&edges, start).filter(|way| way.iter().all(|name| !told.contains(name))) else {
            continue;
        };
        told.extend(&way);
        let next = way.iter().skip(1).chain(way.first());
        let steps: Vec<(&str, &str)> = way.iter().copied().zip(next.copied()).collect();
        let names: Vec<String> = way.iter().chain(way.first()).map(|name| format!("`{name}`")).collect();
        let first = &edges[&steps[0]];
        let note = |step: &(&str, &str)| format!("`{}` imports `{}` in {}", step.0, step.1, edges[step].place());
        found.push(Violation {
            code: codes::PACKAGE_CYCLE,
            message: format!("the packages import each other: {}", names.join(" → ")),
            notes: steps.iter().map(note).collect(),
            index: first.index,
            start: first.edge.start,
            end: first.edge.end,
        });
    }
    found
}

/// The imports that cross a boundary: those against a rule, by the order of the modules, and then the cycles.
#[must_use]
pub fn check(graph: &Graph, boundaries: &Boundaries) -> Vec<Violation> {
    let mut found = against_rules(graph, boundaries);
    if !boundaries.allows_cycles {
        found.extend(cycles(graph, boundaries));
    }
    found
}

/// How many imports go from each package of the workspace to each other.
#[must_use]
pub fn between_packages(graph: &Graph, boundaries: &Boundaries) -> BTreeMap<(String, String), usize> {
    let mut out = BTreeMap::new();
    for import in imports(graph, boundaries).filter(|import| !import.is_inside()) {
        if let Some((_, Some(to))) = import.to {
            *out.entry((import.from.name.clone(), to.name.clone())).or_default() += 1;
        }
    }
    out
}

/// How many imports go from each layer of a package to each other layer, package or module of rt.
#[must_use]
pub fn between_layers(graph: &Graph, boundaries: &Boundaries, root: &Root) -> BTreeMap<(String, String), usize> {
    let mut out = BTreeMap::new();
    for import in imports(graph, boundaries).filter(|import| import.module.root == *root) {
        let Some(layer) = import.from.layer(&import.module.path) else { continue };
        let to = import.names()[0].to_owned();
        if to != layer.name {
            *out.entry((layer.name.clone(), to)).or_default() += 1;
        }
    }
    out
}
