//! The middleware around each route: a `middleware.ts` covers the files of its folder and of those below.

use crate::route_tree::{Node, Tree};
use crate::routes::{above, folder_pattern, host, is_group};

/// The folder of the routes, with the `/` after it.
const ROUTES: &str = "src/routes/";

/// A middleware file. A folder goes before those inside it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Step {
    /// How many folders its path has.
    depth: usize,
    /// Its folder, with a `/` at the end.
    folder: String,
}

impl Step {
    /// The middleware of the file `path`.
    pub fn new(path: &str) -> Self {
        let folder = path.rfind('/').map_or("", |end| &path[..=end]).to_owned();
        Self { depth: folder.matches('/').count(), folder }
    }

    /// Whether the file `path` is in its folder or in one of those below.
    pub fn covers(&self, path: &str) -> bool {
        path.starts_with(&self.folder)
    }

    /// Whether its folder is `folder` or one of those below.
    pub fn is_under(&self, folder: &str) -> bool {
        self.folder.starts_with(folder)
    }

    /// Its folder, with a `/` at the end.
    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// The host and the pattern of the paths that it covers when they have no route. A folder with a group or an
    /// intercepting one in its path has none, for the URL does not say that it is there. Neither has one of a catch-all, nor `src`, which is around all
    /// the others.
    fn pattern(&self) -> Option<(Option<String>, String)> {
        let folder = self.folder.strip_prefix(ROUTES)?;
        let host = host(folder);
        let folder = host.and_then(|_| folder.split_once('/')).map_or(folder, |(_, folder)| folder);
        let is_seen = |part: &str| {
            !is_group(part) && above(part).is_none() && !part.starts_with("[...") && !part.starts_with("[[...")
        };
        folder.split('/').all(is_seen).then(|| (host.map(str::to_owned), folder_pattern(folder)))
    }
}

/// The different lists of middleware of the files of a project.
#[derive(Debug, Default)]
pub(crate) struct Scopes {
    steps: Vec<Step>,
    /// The numbers of the steps of each list, from the outside in.
    pub chains: Vec<Vec<usize>>,
}

impl Scopes {
    /// The scopes of `steps`, which are in order.
    pub fn new(steps: Vec<Step>) -> Self {
        Self { steps, chains: Vec::new() }
    }

    /// The scope of the file `path`; none when no middleware covers it.
    pub fn of(&mut self, path: &str) -> Option<usize> {
        let steps = self.steps.iter().enumerate();
        let chain: Vec<usize> = steps.filter(|(_, step)| step.covers(path)).map(|(number, _)| number).collect();
        if chain.is_empty() {
            return None;
        }
        Some(self.chains.iter().position(|own| *own == chain).unwrap_or_else(|| {
            self.chains.push(chain);
            self.chains.len() - 1
        }))
    }

    /// Makes in `tree` the places of the folders of its steps.
    pub fn reserve(&self, tree: &mut Tree) {
        for (host, pattern) in self.steps.iter().filter_map(Step::pattern) {
            tree.place(host.as_deref(), &pattern);
        }
    }

    /// The scope of each place of `tree`, where the paths that end in no route go. A place of no folder with middleware
    /// has that of the place before it.
    pub fn places(&mut self, tree: &mut Tree) -> Vec<Option<usize>> {
        let folders: Vec<_> =
            self.steps.iter().filter_map(|step| Some((step.pattern()?, step.folder.clone()))).collect();
        let mut own = vec![(0, self.of(ROUTES))];
        let hosts = tree.hosts.iter().map(|(host, root)| (*root, format!("{ROUTES}(host={host})/")));
        own.extend(hosts.map(|(root, folder)| (root, self.of(&folder))));
        for ((host, pattern), folder) in folders {
            own.push((tree.place(host.as_deref(), &pattern), self.of(&folder)));
        }
        let mut scopes: Vec<Option<usize>> = vec![None; tree.nodes.len()];
        for (place, scope) in own {
            scopes[place] = scope.or(scopes[place]);
        }
        // A place comes after the one that leads to it.
        for (at, Node { fixed, parameter, .. }) in tree.nodes.iter().enumerate() {
            for next in fixed.iter().map(|(_, next)| *next).chain(*parameter) {
                scopes[next] = scopes[next].or(scopes[at]);
            }
        }
        scopes
    }
}
