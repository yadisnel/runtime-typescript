//! Where the dependencies of a command are: the project or its workspace, with their lock, and the folder of each
//! package (059 FR-004, FR-011).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use rt_names::MANIFEST_FILE;
use rtc_resolve::boundaries::{self, Boundaries, Rule};
use rtc_resolve::rules::Root;

use crate::lock::{Lock, Package};
use crate::manifest::{Local, Manifest};
use crate::store;
use crate::trouble::Trouble;
use crate::wanted::{Origin, Wanted};
use crate::workspace::Workspace;

/// The project, or the workspace that it is a member of.
#[derive(Clone, Debug)]
pub struct Place {
    /// The folder of `rt.lock`.
    pub root: PathBuf,
    /// The packages whose dependencies are chosen together: the project, or every member.
    pub roots: Vec<Local>,
    /// The workspace, if there is one.
    pub workspace: Option<Workspace>,
}

/// A package on this machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Its folder.
    pub folder: PathBuf,
    /// The packages that its manifest names.
    pub needs: BTreeSet<String>,
}

/// The packages that a project reaches.
#[derive(Clone, Debug, Default)]
pub struct Reached {
    /// Those that are on this machine.
    pub found: BTreeMap<String, Found>,
    /// Those that nobody has downloaded, or that `rt.lock` does not have.
    pub missing: BTreeSet<String>,
}

fn names<'n>(needs: impl Iterator<Item = &'n (String, Wanted)>) -> BTreeSet<String> {
    needs.filter(|(_, wanted)| wanted.origin != Origin::Crate).map(|(name, _)| name.clone()).collect()
}

impl Place {
    /// The place of the project of a folder.
    ///
    /// # Errors
    ///
    /// When a manifest is wrong.
    pub fn of(folder: &Path) -> Result<Self, Trouble> {
        Self::around(Local::read(folder)?)
    }

    /// The place of a project whose manifest is read: the one of an editor is not that of the disk.
    ///
    /// # Errors
    ///
    /// When the manifest of the workspace, or that of another member, is wrong.
    pub fn around(local: Local) -> Result<Self, Trouble> {
        if let Some(mut workspace) = Workspace::find(&local.folder)? {
            if workspace.root.folder == local.folder {
                workspace.root = local.clone();
            }
            if let Some(member) = workspace.members.iter_mut().find(|member| member.folder == local.folder) {
                *member = local;
            }
            let (root, roots) = (workspace.root.folder.clone(), workspace.members.clone());
            return Ok(Self { root, roots, workspace: Some(workspace) });
        }
        Ok(Self { root: local.folder.clone(), roots: vec![local], workspace: None })
    }

    /// The manifest with the registries and the policy: that of the root of the workspace, or that of the project.
    #[must_use]
    pub fn registries(&self) -> &Manifest {
        self.workspace.as_ref().map_or_else(|| &self.roots[0].manifest, |workspace| &workspace.root.manifest)
    }

    /// The manifest file with the registries and the policy.
    #[must_use]
    pub fn manifest_file(&self) -> PathBuf {
        self.root.join(MANIFEST_FILE)
    }

    /// The boundaries that the imports of a project and of the members of its workspace keep.
    #[must_use]
    pub fn boundaries(&self, project: &Local) -> Boundaries {
        let table = self.workspace.as_ref().and_then(|workspace| workspace.root.manifest.workspace.as_ref());
        let placed = |rule: &Rule, folder: Option<&str>| {
            let file = folder.filter(|folder| *folder != ".").map_or(String::new(), |folder| format!("{folder}/"));
            Rule { place: format!("{file}{MANIFEST_FILE}:{}", rule.place), ..rule.clone() }
        };
        let package = |local: &Local| {
            let path = self.workspace.as_ref().map(|workspace| workspace.path(local));
            let own = &local.manifest.boundaries;
            let is_project = local.folder == project.folder;
            let root = if is_project { Root::Project } else { Root::Dependency(local.name().to_owned()) };
            let rules = own.rules.iter().map(|rule| placed(rule, path.as_deref())).collect();
            let name = local.name().to_owned();
            (root, boundaries::Package { name, path, layers: own.layers.clone(), rules })
        };
        Boundaries {
            packages: self.roots.iter().map(package).collect(),
            rules: table.iter().flat_map(|table| &table.rules).map(|rule| placed(rule, None)).collect(),
            allows_cycles: table.is_some_and(|table| table.allows_cycles),
        }
    }

    /// The folder of `rt vendor`, when the packages are read from there.
    #[must_use]
    pub fn vendor(&self) -> Option<PathBuf> {
        self.registries().vendor.as_ref().map(|folder| self.root.join(folder))
    }

    /// The folder of a locked package, which may not be there. Without a cache there is only that of `rt vendor`.
    #[must_use]
    pub fn folder(&self, package: &Package, cache: Option<&Path>) -> Option<PathBuf> {
        if let Some(path) = package.source.strip_prefix("path+") {
            return Some(self.root.join(path));
        }
        match self.vendor() {
            Some(vendor) => Some(vendor.join(&package.name)),
            None => Some(store::folder(cache?, package.checksum.as_deref()?)),
        }
    }

    /// The packages that the project of a folder reaches, as the lock leaves them. The folders are not read through:
    /// [`crate::prepare`] has checked their content.
    ///
    /// # Errors
    ///
    /// When the lock or the manifest of a folder is wrong.
    pub fn reached(&self, project: &Local, cache: Option<&Path>) -> Result<Reached, Trouble> {
        let lock = Lock::read(&self.root)?.unwrap_or_default();
        let mut out = Reached::default();
        let mut pending: VecDeque<(String, Option<PathBuf>)> = VecDeque::new();
        self.queue(project, project.manifest.needs.iter().chain(&project.manifest.dev_needs), &mut pending)?;
        while let Some((name, local)) = pending.pop_front() {
            if out.found.contains_key(&name) || out.missing.contains(&name) {
                continue;
            }
            let locked = lock.packages.iter().find(|package| package.name == name);
            let local = local.or_else(|| Some(self.root.join(locked?.source.strip_prefix("path+")?)));
            if let Some(folder) = local {
                let local = Local::read(&folder)?;
                self.queue(&local, local.manifest.needs.iter(), &mut pending)?;
                out.found
                    .insert(name, Found { folder: local.folder.clone(), needs: names(local.manifest.needs.iter()) });
                continue;
            }
            let folder = locked.and_then(|package| self.folder(package, cache)).filter(|folder| folder.is_dir());
            let Some((folder, package)) = folder.zip(locked) else {
                out.missing.insert(name);
                continue;
            };
            pending.extend(package.dependencies.iter().map(|need| (need.clone(), None)));
            out.found.insert(name, Found { folder, needs: package.dependencies.iter().cloned().collect() });
        }
        Ok(out)
    }

    /// Queues what a manifest of this machine needs, with the folder of what comes from one.
    fn queue<'n>(
        &self,
        of: &Local,
        needs: impl Iterator<Item = &'n (String, Wanted)>,
        pending: &mut VecDeque<(String, Option<PathBuf>)>,
    ) -> Result<(), Trouble> {
        let mut other = None;
        for (name, wanted) in needs {
            let folder = match &wanted.origin {
                Origin::Crate => continue,
                Origin::Path(path) => Some(of.folder.join(path)),
                Origin::Workspace => {
                    let own = self.workspace.as_ref().filter(|own| own.members.iter().any(|m| m.folder == of.folder));
                    let workspace = match (own, &other) {
                        (Some(own), _) => Some(own),
                        (None, None) => other.insert(Workspace::find(&of.folder)?).as_ref(),
                        (None, Some(found)) => found.as_ref(),
                    };
                    workspace.and_then(|workspace| in_workspace(workspace, name))
                }
                Origin::Registry(_) | Origin::Git(..) => None,
            };
            pending.push_back((name.clone(), folder));
        }
        Ok(())
    }
}

/// The folder of a package that a workspace names: a member, or a path that its members share.
fn in_workspace(workspace: &Workspace, name: &str) -> Option<PathBuf> {
    if let Some(member) = workspace.member(name) {
        return Some(member.folder.clone());
    }
    match &workspace.shared(name)?.origin {
        Origin::Path(path) => Some(workspace.root.folder.join(path)),
        _ => None,
    }
}
