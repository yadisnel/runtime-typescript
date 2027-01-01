//! `rt tree`: the packages that a project needs (`contracts/api-dependencies.md`), and with `--modules` the packages
//! of its workspace and their layers, with the imports between them (`contracts/api-workspaces.md`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use rt_json_core::Value as Json;
use rt_pkg::lock::{Lock, Package};
use rt_pkg::place::Place;
use rt_pkg::wanted::Origin;
use rt_project::analysis::packages;
use rt_project::disk::Disk;
use rt_project::pool::{Threads, deep};
use rt_project::project::{Project, ProjectError};
use rtc_resolve::boundaries::{between_layers, between_packages};
use rtc_resolve::rules::Root;

use crate::args::{Invocation, UsageError};
use crate::cmd::check::without_project;
use crate::cmd::deps::{json, object};
use crate::cmd::project;
use crate::cmd::session::{open, ready};
use crate::commands::{Output, exit};

/// Prints the graph that was asked for.
pub fn run(invocation: &Invocation) -> Output {
    let of_modules = ["--layers", "--format"].into_iter().find(|name| invocation.has(name));
    if let Some(name) = of_modules.filter(|_| !invocation.has("--modules")) {
        let message = format!("`{name}` goes with `--modules`");
        return Output::usage(&UsageError { message, command: Some("tree") });
    }
    let done = project(invocation).and_then(|project| {
        if invocation.has("--modules") { modules(invocation, project) } else { needs(invocation, &project) }
    });
    done.unwrap_or_else(|error| without_project(invocation, error))
}

/// A package of the graph: what it says of itself, and what it needs.
struct Node {
    shown: String,
    needs: Vec<String>,
}

/// The packages of the lock and of this machine, by their names.
struct Graph {
    nodes: BTreeMap<String, Node>,
    /// The packages of the project or of its workspace.
    roots: Vec<String>,
}

impl Graph {
    fn of(place: &Place, lock: &Lock, project: &Project) -> Self {
        let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
        for package in &lock.packages {
            let Package { name, version, source, dependencies, .. } = package;
            let from = source.replacen('+', " ", 1);
            nodes.insert(
                name.clone(),
                Node { shown: format!("{name} {version} ({from})"), needs: dependencies.clone() },
            );
        }
        let mut roots = Vec::new();
        for local in &place.roots {
            let Some((name, version)) = &local.manifest.package else { continue };
            let all = local.manifest.needs.iter().chain(&local.manifest.dev_needs);
            let needs: BTreeSet<&String> =
                all.filter(|(_, wanted)| wanted.origin != Origin::Crate).map(|(name, _)| name).collect();
            let node = Node { shown: format!("{name} {version}"), needs: needs.into_iter().cloned().collect() };
            nodes.insert(name.clone(), node);
            // At a root without a package the whole workspace is shown.
            if local.folder == project.folder || project.manifest.packages.package.is_none() {
                roots.push(name.clone());
            }
        }
        Self { nodes, roots }
    }

    /// The graph from the packages to those that need them.
    fn inverted(self, name: &str) -> Self {
        let users = |name: &String| {
            let needs = |(user, node): (&String, &Node)| node.needs.contains(name).then(|| user.clone());
            self.nodes.iter().filter_map(needs).collect()
        };
        let node =
            |(name, node): (&String, &Node)| (name.clone(), Node { shown: node.shown.clone(), needs: users(name) });
        Self { nodes: self.nodes.iter().map(node).collect(), roots: vec![name.to_owned()] }
    }

    /// Writes what a package needs under it; `before` is the text at the left of the lines.
    fn write(&self, name: &str, before: &str, depth: usize, told: &mut BTreeSet<String>, out: &mut String) {
        let Some(node) = self.nodes.get(name).filter(|_| depth > 0) else { return };
        for (at, need) in node.needs.iter().enumerate() {
            let is_last = at + 1 == node.needs.len();
            let (branch, below) = if is_last { ("└── ", "    ") } else { ("├── ", "│   ") };
            let found = self.nodes.get(need);
            // At the last level nothing is printed under it.
            let is_new = if depth > 1 { told.insert(need.clone()) } else { !told.contains(need) };
            let is_told = found.is_some_and(|found| !found.needs.is_empty()) && !is_new;
            let shown = found.map_or(need.as_str(), |found| &found.shown);
            // Writing to a string cannot fail.
            let _ = writeln!(out, "{before}{branch}{shown}{}", if is_told { " (*)" } else { "" });
            if !is_told {
                self.write(need, &format!("{before}{below}"), depth - 1, told, out);
            }
        }
    }

    fn text(&self, depth: usize) -> String {
        let (mut out, mut told) = (String::new(), BTreeSet::new());
        for root in &self.roots {
            told.insert(root.clone());
            let _ = writeln!(out, "{}", self.nodes.get(root).map_or(root.as_str(), |node| &node.shown));
            self.write(root, "", depth, &mut told, &mut out);
        }
        out
    }
}

fn needs(invocation: &Invocation, project: &Project) -> Result<Output, ProjectError> {
    let mut session = open(invocation, project)?;
    let (lock, _) = session.ready()?;
    let mut graph = Graph::of(&session.place, &lock, project);
    if let Some(name) = invocation.value("--invert") {
        if !graph.nodes.contains_key(name) {
            return Ok(Output::error(&format!("nothing needs a package `{name}`"), exit::USAGE));
        }
        graph = graph.inverted(name);
    }
    let depth = invocation.value("--depth").and_then(|depth| depth.parse().ok()).unwrap_or(usize::MAX);
    Ok(Output::text(graph.text(depth)))
}

type Edges = BTreeMap<(String, String), usize>;

/// The packages of a workspace and the imports between them.
#[derive(Default)]
struct Modules {
    /// Each package with its path.
    packages: Vec<(String, String)>,
    edges: Edges,
    /// The imports between the layers of each package, when they are asked for.
    layers: Option<BTreeMap<String, Edges>>,
}

fn modules(invocation: &Invocation, project: Project) -> Result<Output, ProjectError> {
    let project = ready(invocation, project)?;
    let place = project.place()?;
    let threads = Threads::of(invocation.value("--jobs"));
    let mut all = Modules { layers: invocation.has("--layers").then(BTreeMap::new), ..Modules::default() };
    for local in &place.roots {
        let member = Project::find(&local.folder, Some(rt_names::MANIFEST_FILE))?;
        let found = deep(|| packages(&member, threads, &Disk))?;
        let name = local.name().to_owned();
        let path = place.workspace.as_ref().map_or_else(|| ".".to_owned(), |workspace| workspace.path(local));
        // The graph of a member has the others too, whose own edges are those of their graphs.
        let edges = between_packages(&found.graph, &found.boundaries);
        all.edges.extend(edges.into_iter().filter(|((from, _), _)| *from == name));
        if let Some(layers) = &mut all.layers {
            let edges = between_layers(&found.graph, &found.boundaries, &Root::Project);
            if !edges.is_empty() {
                layers.insert(name.clone(), edges);
            }
        }
        all.packages.push((name, path));
    }
    Ok(match invocation.value("--format") {
        Some("json") => json(&all.json()),
        Some("dot") => Output::text(all.dot()),
        _ => Output::text(all.text()),
    })
}

fn imports(count: usize) -> String {
    format!("{count} {}", if count == 1 { "import" } else { "imports" })
}

impl Modules {
    fn text(&self) -> String {
        let mut out = String::new();
        for (name, path) in &self.packages {
            let _ = writeln!(out, "{name} ({path})");
            for ((_, to), count) in self.edges.iter().filter(|((from, _), _)| from == name) {
                let _ = writeln!(out, "  → {to}: {}", imports(*count));
            }
            for ((from, to), count) in self.layers.iter().filter_map(|layers| layers.get(name)).flatten() {
                let _ = writeln!(out, "  {from} → {to}: {}", imports(*count));
            }
        }
        out
    }

    fn dot(&self) -> String {
        let mut out = String::from("digraph modules {\n");
        for (name, _) in &self.packages {
            let _ = writeln!(out, "  \"{name}\";");
        }
        for ((from, to), count) in &self.edges {
            let _ = writeln!(out, "  \"{from}\" -> \"{to}\" [label=\"{count}\"];");
        }
        for (at, (package, edges)) in self.layers.iter().flatten().enumerate() {
            let _ = writeln!(out, "  subgraph cluster_{at} {{\n    label=\"{package}\";");
            for ((from, to), count) in edges {
                let node = |name: &str| format!("\"{package}: {name}\" ");
                let _ = writeln!(out, "    {}-> {}[label=\"{count}\"];", node(from), node(to));
            }
            out.push_str("  }\n");
        }
        out + "}\n"
    }

    fn json(&self) -> Json {
        let edge = |((from, to), count): (&(String, String), &usize)| {
            let count = u32::try_from(*count).unwrap_or(u32::MAX);
            object([
                ("from", Json::from(from.as_str())),
                ("to", Json::from(to.as_str())),
                ("imports", Json::from(count)),
            ])
        };
        let edges = |edges: &Edges| Json::Array(edges.iter().map(edge).collect());
        let package = |(name, path): &(String, String)| {
            let layers = self.layers.as_ref().and_then(|layers| layers.get(name)).map(edges);
            let layers = layers.unwrap_or_else(|| Json::Array(Vec::new()));
            object([("name", Json::from(name.as_str())), ("path", Json::from(path.as_str())), ("layers", layers)])
        };
        let packages = self.packages.iter().map(package).collect();
        object([("packages", Json::Array(packages)), ("imports", edges(&self.edges))])
    }
}
