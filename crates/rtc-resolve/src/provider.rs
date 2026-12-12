//! How the resolver reads files: the driver implements [`SourceProvider`] over the disk; [`MemoryProvider`] holds a
//! tree in memory for tests and fuzzing. Paths are absolute, with `/`.

use std::collections::BTreeMap;

/// The most symbolic links one path may go through, as Linux's `MAXSYMLINKS`.
const MAX_LINKS: usize = 40;

/// An entry of a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its exact name.
    pub name: String,
    /// Whether it is a folder, after links.
    pub dir: bool,
}

/// Read access to the files of a build.
pub trait SourceProvider {
    /// The bytes of a file, after links.
    fn read(&self, path: &str) -> Option<Vec<u8>>;
    /// The entries of a folder with their exact names, after links.
    fn entries(&self, dir: &str) -> Option<Vec<Entry>>;
    /// The path after every symbolic link, normalized, if it exists.
    fn real_path(&self, path: &str) -> Option<String>;
}

/// What a node of the tree is.
#[derive(Clone, Debug)]
enum Kind {
    File(Vec<u8>),
    Dir,
    Link(String),
}

/// A node of the tree: its kind, and the nodes under its name. A node keeps its children when its kind changes, and
/// only a folder's children are reached, so a file or a link hides what was added under its path.
#[derive(Clone, Debug)]
struct Node {
    kind: Kind,
    children: BTreeMap<String, usize>,
}

/// The index of the root folder.
const ROOT: usize = 0;

/// A tree of files, folders and symbolic links in memory. Each step of a path is one lookup by name among the
/// children of a folder, so resolving a path costs its length.
#[derive(Clone, Debug)]
pub struct MemoryProvider {
    nodes: Vec<Node>,
}

impl Default for MemoryProvider {
    fn default() -> Self {
        Self { nodes: vec![Node { kind: Kind::Dir, children: BTreeMap::new() }] }
    }
}

impl MemoryProvider {
    /// Adds a file, and its folders.
    pub fn insert_file(&mut self, path: &str, bytes: Vec<u8>) {
        self.insert(path, Kind::File(bytes));
    }

    /// Adds a folder, and its parents.
    pub fn insert_dir(&mut self, path: &str) {
        self.insert(path, Kind::Dir);
    }

    /// Adds a symbolic link to `target`, absolute or relative to the link's folder.
    pub fn insert_link(&mut self, path: &str, target: &str) {
        self.insert(path, Kind::Link(target.to_owned()));
    }

    /// Adds a node and its folders under the path's normal form: as on Linux, no entry is named `.` or `..`, and `..`
    /// above the root stays at the root. A folder of the path that is already there keeps its kind; the node at the
    /// path takes the new kind.
    fn insert(&mut self, path: &str, kind: Kind) {
        let mut parts: Vec<&str> = Vec::new();
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                name => parts.push(name),
            }
        }
        let Some((last, folders)) = parts.split_last() else { return };
        let mut at = ROOT;
        for name in folders {
            at = self.child(at, name, Kind::Dir, false);
        }
        self.child(at, last, kind, true);
    }

    /// The child `name` of node `at`, added with `kind` if missing; an existing child takes `kind` when `replace`.
    fn child(&mut self, at: usize, name: &str, kind: Kind, replace: bool) -> usize {
        if let Some(&index) = self.nodes[at].children.get(name) {
            if replace {
                self.nodes[index].kind = kind;
            }
            return index;
        }
        let index = self.nodes.len();
        self.nodes.push(Node { kind, children: BTreeMap::new() });
        self.nodes[at].children.insert(name.to_owned(), index);
        index
    }

    /// The real path and the node at a path whose folders hold no links, after the links of its last part.
    fn resolve(&self, path: &str) -> Option<(String, usize)> {
        // The folders walked so far, with the name of each; the root is the bottom of the stack.
        let mut walked: Vec<(usize, String)> = Vec::new();
        let mut pending: Vec<String> = split(path).into_iter().rev().collect();
        let mut hops = 0;
        while let Some(part) = pending.pop() {
            match part.as_str() {
                "." | "" => continue,
                ".." => {
                    walked.pop();
                    continue;
                }
                _ => {}
            }
            let here = walked.last().map_or(ROOT, |(index, _)| *index);
            let index = *self.nodes[here].children.get(&part)?;
            match &self.nodes[index].kind {
                Kind::Link(target) => {
                    hops += 1;
                    if hops > MAX_LINKS {
                        return None;
                    }
                    if target.starts_with('/') {
                        walked.clear();
                    }
                    pending.extend(split(target).into_iter().rev());
                }
                Kind::File(_) if !pending.is_empty() => return None,
                _ => walked.push((index, part)),
            }
        }
        let names: Vec<&str> = walked.iter().map(|(_, name)| name.as_str()).collect();
        let real = if names.is_empty() { "/".to_owned() } else { format!("/{}", names.join("/")) };
        Some((real, walked.last().map_or(ROOT, |(index, _)| *index)))
    }
}

/// The parts of a path.
fn split(path: &str) -> Vec<String> {
    path.split('/').map(str::to_owned).collect()
}

impl SourceProvider for MemoryProvider {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let (_, index) = self.resolve(path)?;
        match &self.nodes[index].kind {
            Kind::File(bytes) => Some(bytes.clone()),
            _ => None,
        }
    }

    fn entries(&self, dir: &str) -> Option<Vec<Entry>> {
        let (real, index) = self.resolve(dir)?;
        if !matches!(self.nodes[index].kind, Kind::Dir) {
            return None;
        }
        let prefix = if real == "/" { real.clone() } else { format!("{real}/") };
        let entries = self.nodes[index]
            .children
            .iter()
            .map(|(name, &child)| {
                let dir = match &self.nodes[child].kind {
                    Kind::Dir => true,
                    Kind::File(_) => false,
                    Kind::Link(_) => self
                        .resolve(&format!("{prefix}{name}"))
                        .is_some_and(|(_, target)| matches!(self.nodes[target].kind, Kind::Dir)),
                };
                Entry { name: name.clone(), dir }
            })
            .collect();
        Some(entries)
    }

    fn real_path(&self, path: &str) -> Option<String> {
        self.resolve(path).map(|(real, _)| real)
    }
}
