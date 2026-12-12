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

/// The node of the root folder, which the map does not hold.
const ROOT: Node = Node::Dir;

/// A node of the tree.
#[derive(Clone, Debug)]
enum Node {
    File(Vec<u8>),
    Dir,
    Link(String),
}

/// A tree of files, folders and symbolic links in memory.
#[derive(Clone, Debug, Default)]
pub struct MemoryProvider {
    nodes: BTreeMap<String, Node>,
}

impl MemoryProvider {
    /// Adds a file, and its folders.
    pub fn insert_file(&mut self, path: &str, bytes: Vec<u8>) {
        self.insert(path, Node::File(bytes));
    }

    /// Adds a folder, and its parents.
    pub fn insert_dir(&mut self, path: &str) {
        self.insert(path, Node::Dir);
    }

    /// Adds a symbolic link to `target`, absolute or relative to the link's folder.
    pub fn insert_link(&mut self, path: &str, target: &str) {
        self.insert(path, Node::Link(target.to_owned()));
    }

    /// Adds a node and its folders under the path's normal form: as on Linux, no entry is named `.` or `..`, and `..`
    /// above the root stays at the root.
    fn insert(&mut self, path: &str, node: Node) {
        let mut parts: Vec<String> = Vec::new();
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                name => parts.push(name.to_owned()),
            }
        }
        for end in 1..parts.len() {
            self.nodes.entry(join(&parts[..end])).or_insert(Node::Dir);
        }
        if !parts.is_empty() {
            self.nodes.insert(join(&parts), node);
        }
    }

    /// The node at a path whose folders hold no links, after the links of its last part.
    fn resolve(&self, path: &str) -> Option<(String, &Node)> {
        let mut parts: Vec<String> = Vec::new();
        let mut pending: Vec<String> = split(path).into_iter().rev().collect();
        let mut hops = 0;
        while let Some(part) = pending.pop() {
            match part.as_str() {
                "." | "" => continue,
                ".." => {
                    parts.pop();
                    continue;
                }
                _ => {}
            }
            parts.push(part);
            let here = join(&parts);
            match self.nodes.get(&here)? {
                Node::Link(target) => {
                    hops += 1;
                    if hops > MAX_LINKS {
                        return None;
                    }
                    parts.pop();
                    if target.starts_with('/') {
                        parts.clear();
                    }
                    pending.extend(split(target).into_iter().rev());
                }
                Node::File(_) if !pending.is_empty() => return None,
                _ => {}
            }
        }
        // Every part the loop kept exists, and the root is the one folder without a node.
        let here = join(&parts);
        let node = self.nodes.get(&here).unwrap_or(&ROOT);
        Some((here, node))
    }
}

/// The parts of a path.
fn split(path: &str) -> Vec<String> {
    path.split('/').map(str::to_owned).collect()
}

/// An absolute path from its parts.
fn join(parts: &[String]) -> String {
    if parts.is_empty() { "/".to_owned() } else { format!("/{}", parts.join("/")) }
}

impl SourceProvider for MemoryProvider {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        match self.resolve(path)?.1 {
            Node::File(bytes) => Some(bytes.clone()),
            _ => None,
        }
    }

    fn entries(&self, dir: &str) -> Option<Vec<Entry>> {
        let (real, node) = self.resolve(dir)?;
        if !matches!(node, Node::Dir) {
            return None;
        }
        let prefix = if real == "/" { real.clone() } else { format!("{real}/") };
        // The keys under the folder are one range of the sorted map; keys never end with `/`, so what follows the
        // prefix is never empty.
        let entries = self
            .nodes
            .range::<str, _>((std::ops::Bound::Included(prefix.as_str()), std::ops::Bound::Unbounded))
            .map(|(key, _)| key)
            .take_while(|key| key.starts_with(&prefix))
            .filter_map(|key| key.strip_prefix(&prefix).filter(|rest| !rest.contains('/')))
            .map(|name| {
                let path = format!("{prefix}{name}");
                let dir = matches!(self.resolve(&path), Some((_, Node::Dir)));
                Entry { name: name.to_owned(), dir }
            })
            .collect();
        Some(entries)
    }

    fn real_path(&self, path: &str) -> Option<String> {
        self.resolve(path).map(|(real, _)| real)
    }
}
