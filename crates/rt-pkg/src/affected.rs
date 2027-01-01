//! The members of a workspace that a change affects: those whose files are other since a commit, and those
//! that depend on them.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use crate::git::changed;
use crate::manifest::Local;
use crate::place::in_workspace;
use crate::trouble::Trouble;
use crate::wanted::{Origin, Wanted};
use crate::workspace::Workspace;

/// The files of the root that every member reads.
const SHARED: [&str; 2] = [rt_names::MANIFEST_FILE, rt_names::LOCK_FILE];

/// The packages of this machine that the members reach, by their folders, each with the folders of those it needs.
type Graph = BTreeMap<PathBuf, BTreeSet<PathBuf>>;

impl Workspace {
    /// The members that the work since a commit affects: what git has as changed, and the files that it does not know.
    ///
    /// # Errors
    ///
    /// When the root is in no repository, the repository does not have the commit, or the manifest of a package that a
    /// member needs is wrong.
    pub fn affected_since(&self, reference: &str) -> Result<Vec<&Local>, Trouble> {
        let of = |folder: &Path| {
            let paths = changed(folder, reference)?;
            Ok::<_, String>(paths.into_iter().map(|path| folder.join(path)).collect::<Vec<_>>())
        };
        let mut paths = of(&self.root.folder).map_err(Trouble::Missing)?;
        let graph = self.graph()?;
        for folder in graph.keys().filter(|folder| !folder.starts_with(&self.root.folder)) {
            // Of a folder without that commit nobody knows what changed, so it counts as another one.
            paths.extend(of(folder).unwrap_or_else(|_| vec![folder.join(rt_names::MANIFEST_FILE)]));
        }
        Ok(self.affected_in(&graph, &paths))
    }

    /// The members that a change of these files affects.
    ///
    /// # Errors
    ///
    /// When the manifest of a package that a member needs is wrong.
    pub fn affected(&self, paths: &[PathBuf]) -> Result<Vec<&Local>, Trouble> {
        Ok(self.affected_in(&self.graph()?, paths))
    }

    fn affected_in(&self, graph: &Graph, paths: &[PathBuf]) -> Vec<&Local> {
        if SHARED.iter().any(|name| paths.contains(&self.root.folder.join(name))) {
            return self.members.iter().collect();
        }
        let holder = |path: &PathBuf| {
            let holders = graph.keys().filter(|folder| path.starts_with(folder));
            holders.max_by_key(|folder| folder.components().count())
        };
        let mut found: BTreeSet<&PathBuf> = paths.iter().filter_map(holder).collect();
        // Each turn takes those that need one that is taken, until none is left.
        loop {
            let needs_one = |needs: &BTreeSet<PathBuf>| needs.iter().any(|need| found.contains(need));
            let more: Vec<&PathBuf> = graph
                .iter()
                .filter(|(folder, needs)| !found.contains(folder) && needs_one(needs))
                .map(|(folder, _)| folder)
                .collect();
            if more.is_empty() {
                break;
            }
            found.extend(more);
        }
        self.members.iter().filter(|member| found.contains(&member.folder)).collect()
    }

    fn graph(&self) -> Result<Graph, Trouble> {
        let mut graph = Graph::new();
        let mut pending: VecDeque<Local> = self.members.iter().cloned().collect();
        while let Some(local) = pending.pop_front() {
            if graph.contains_key(&local.folder) {
                continue;
            }
            let needs = self.folders(&local)?;
            for folder in needs.iter().filter(|folder| !graph.contains_key(*folder)) {
                pending.push_back(Local::read(folder)?);
            }
            graph.insert(local.folder, needs);
        }
        Ok(graph)
    }

    /// The folders of the packages that one of this machine needs.
    fn folders(&self, local: &Local) -> Result<BTreeSet<PathBuf>, Trouble> {
        let is_member = self.members.iter().any(|member| member.folder == local.folder);
        // What a package needs for its tests is only for the members.
        let of_tests = local.manifest.dev_needs.iter().filter(|_| is_member);
        let needs: Vec<&(String, Wanted)> = local.manifest.needs.iter().chain(of_tests).collect();
        let is_shared = needs.iter().any(|(_, wanted)| wanted.origin == Origin::Workspace);
        let other = if is_member || !is_shared { None } else { Self::find(&local.folder)? };
        let workspace = if is_member { Some(self) } else { other.as_ref() };
        let folder = |(name, wanted): &(String, Wanted)| match &wanted.origin {
            Origin::Workspace => in_workspace(workspace?, name),
            Origin::Path(path) => Some(local.folder.join(path)),
            _ => None,
        };
        // One that is not there is an error of the command that reads the packages.
        Ok(needs.into_iter().filter_map(folder).filter_map(|folder| folder.canonicalize().ok()).collect())
    }
}
