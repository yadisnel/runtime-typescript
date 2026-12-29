//! The members of a workspace that a change affects (059 FR-017): those whose files are other since a commit, and those
//! that depend on them.

use std::collections::BTreeSet;
use std::path::Path;

use crate::git::changed;
use crate::manifest::Local;
use crate::trouble::Trouble;
use crate::wanted::Origin;
use crate::workspace::Workspace;

/// The files of the root that every member reads.
const SHARED: [&str; 2] = [rt_names::MANIFEST_FILE, rt_names::LOCK_FILE];

impl Workspace {
    /// The members that the work since a commit affects: what git has as changed, and the files that it does not know.
    ///
    /// # Errors
    ///
    /// When the root is in no repository, or the repository does not have the commit.
    pub fn affected_since(&self, reference: &str) -> Result<Vec<&Local>, Trouble> {
        let paths = changed(&self.root.folder, reference).map_err(Trouble::Missing)?;
        Ok(self.affected(&paths))
    }

    /// The members that a change of these files affects. The paths are from the root.
    #[must_use]
    pub fn affected(&self, paths: &[String]) -> Vec<&Local> {
        if paths.iter().any(|path| SHARED.contains(&path.as_str())) {
            return self.members.iter().collect();
        }
        let holder = |path: &String| {
            let path = self.root.folder.join(path);
            let holders = self.members.iter().filter(|member| path.starts_with(&member.folder));
            holders.max_by_key(|member| member.folder.components().count())
        };
        let mut found: BTreeSet<&Path> =
            paths.iter().filter_map(holder).map(|member| member.folder.as_path()).collect();
        // Each turn takes those that need one that is taken, until none is left.
        loop {
            let is_new = |member: &&Local| !found.contains(member.folder.as_path());
            let more: Vec<&Path> = self
                .members
                .iter()
                .filter(is_new)
                .filter(|member| self.needs(member, &found))
                .map(|member| member.folder.as_path())
                .collect();
            if more.is_empty() {
                break;
            }
            found.extend(more);
        }
        self.members.iter().filter(|member| found.contains(member.folder.as_path())).collect()
    }

    /// Whether a member depends on one of these folders.
    fn needs(&self, member: &Local, folders: &BTreeSet<&Path>) -> bool {
        member.manifest.needs.iter().chain(&member.manifest.dev_needs).any(|(name, wanted)| {
            let folder = match &wanted.origin {
                Origin::Workspace => self.member(name).map(|other| other.folder.clone()),
                Origin::Path(path) => member.folder.join(path).canonicalize().ok(),
                _ => None,
            };
            folder.is_some_and(|folder| folders.contains(folder.as_path()))
        })
    }
}
