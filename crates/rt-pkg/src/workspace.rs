//! A workspace: the packages of one repository that share a lock, a cache and their versions.

use std::fs;
use std::path::{Component, Path, PathBuf};

use rt_names::MANIFEST_FILE;
use rtc_resolve::glob::{matches, matches_part};

use crate::manifest::{Local, WorkspaceTable};
use crate::trouble::Trouble;
use crate::wanted::Wanted;

/// The folders that hold no member: what tools write.
const WRITTEN: [&str; 3] = ["target", "dist", "node_modules"];

/// A workspace and its members.
#[derive(Clone, Debug)]
pub struct Workspace {
    /// The folder of its root and its manifest.
    pub root: Local,
    /// The members, by the order of their paths; the root is one when it has a package.
    pub members: Vec<Local>,
}

impl Workspace {
    /// The workspace that a folder is of: the nearest one whose root is there or above, and that has it as a member.
    ///
    /// # Errors
    ///
    /// When a manifest on the way, or that of a member, is wrong.
    pub fn find(folder: &Path) -> Result<Option<Self>, Trouble> {
        // A project in memory has a folder that the disk does not.
        let folder = folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf());
        for above in folder.ancestors().filter(|above| above.join(MANIFEST_FILE).is_file()) {
            // A project above that is wrong is of no interest when it is no workspace.
            let is_workspace =
                fs::read_to_string(above.join(MANIFEST_FILE)).is_ok_and(|text| text.contains("workspace"));
            if !is_workspace {
                continue;
            }
            let root = Local::read(above)?;
            let Some(table) = &root.manifest.workspace else { continue };
            let is_member = relative(above, &folder).is_some_and(|path| path == "." || is_member(table, &path));
            if is_member {
                return Self::of(root).map(Some);
            }
        }
        Ok(None)
    }

    /// The workspace of a root.
    fn of(root: Local) -> Result<Self, Trouble> {
        let table = root.manifest.workspace.clone().unwrap_or_default();
        let mut folders: Vec<PathBuf> = Vec::new();
        for pattern in &table.members {
            let parts: Vec<&str> = pattern.split('/').filter(|part| !matches!(*part, "" | ".")).collect();
            let before = folders.len();
            expand(&root.folder, &parts, &mut folders);
            if folders.len() == before && !pattern.contains('*') {
                return Err(without_package(&root, "members", pattern));
            }
        }
        folders.sort();
        folders.dedup();
        folders.retain(|folder| relative(&root.folder, folder).is_some_and(|path| is_member(&table, &path)));
        let mut members: Vec<Local> = Vec::new();
        members.extend(root.manifest.package.is_some().then(|| root.clone()));
        for folder in folders {
            let member = Local::read(&folder)?;
            if let Some(other) = members.iter().find(|other| other.name() == member.name()) {
                let (name, one, two) = (member.name(), other.folder.display(), member.folder.display());
                return Err(Trouble::Missing(format!("two members are called `{name}`: `{one}` and `{two}`")));
            }
            members.push(member);
        }
        let found = Self { root, members };
        let is_of_none = |pattern: &&String| !found.members.iter().any(|one| matches(pattern, &found.path(one)));
        match table.default_members.iter().find(is_of_none) {
            Some(pattern) => Err(without_package(&found.root, "default-members", pattern)),
            None => Ok(found),
        }
    }

    /// The table of the root.
    fn table(&self) -> Option<&WorkspaceTable> {
        self.root.manifest.workspace.as_ref()
    }

    /// The version that the members share of a package.
    #[must_use]
    pub fn shared(&self, name: &str) -> Option<&Wanted> {
        self.table()?.dependencies.iter().find(|(shared, _)| shared == name).map(|(_, wanted)| wanted)
    }

    /// The member with a name.
    #[must_use]
    pub fn member(&self, name: &str) -> Option<&Local> {
        self.members.iter().find(|member| member.name() == name)
    }

    /// The path of a member from the root, with `/`.
    #[must_use]
    pub fn path(&self, member: &Local) -> String {
        relative(&self.root.folder, &member.folder).unwrap_or_default()
    }

    /// The members that a command at the root takes: those of `default-members`, or all.
    #[must_use]
    pub fn usual(&self) -> Vec<&Local> {
        let patterns = self.table().map(|table| table.default_members.as_slice()).unwrap_or_default();
        let is_usual = |member: &&Local| {
            patterns.is_empty() || patterns.iter().any(|pattern| matches(pattern, &self.path(member)))
        };
        self.members.iter().filter(is_usual).collect()
    }
}

/// A folder that a key of the table says and that is no package of the workspace.
fn without_package(root: &Local, key: &str, pattern: &str) -> Trouble {
    let manifest = root.folder.join(MANIFEST_FILE);
    Trouble::Missing(format!("`workspace.{key}` has `{pattern}`, which is no package: `{}`", manifest.display()))
}

/// Whether a path from the root is that of a member.
fn is_member(table: &WorkspaceTable, path: &str) -> bool {
    let any = |patterns: &[String]| patterns.iter().any(|pattern| matches(pattern, path));
    any(&table.members) && !any(&table.exclude)
}

/// The folders with a manifest that a pattern takes.
fn expand(folder: &Path, pattern: &[&str], out: &mut Vec<PathBuf>) {
    let Some((first, rest)) = pattern.split_first() else {
        out.extend(folder.join(MANIFEST_FILE).is_file().then(|| folder.to_path_buf()));
        return;
    };
    if !first.contains('*') {
        return expand(&folder.join(first), rest, out);
    }
    let is_deep = *first == "**";
    if is_deep {
        expand(folder, rest, out);
    }
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_source = !name.starts_with('.') && !WRITTEN.contains(&name.as_str());
        let path = entry.path();
        // A link may lead to a folder above, and the folders of any depth would have no end.
        let is_folder = if is_deep { entry.file_type().is_ok_and(|kind| kind.is_dir()) } else { path.is_dir() };
        if is_folder && is_source && (is_deep || matches_part(first, &name)) {
            expand(&path, if is_deep { pattern } else { rest }, out);
        }
    }
}

/// The path to a folder from another one, with `/`; `.` for the same one. Both are absolute and without links.
#[must_use]
pub fn relative(from: &Path, to: &Path) -> Option<String> {
    let common = from.components().zip(to.components()).take_while(|(a, b)| a == b).count();
    let up = from.components().skip(common).map(|_| "..".to_owned());
    let down = to.components().skip(common).map(|part| match part {
        Component::Normal(name) => name.to_str().map(str::to_owned),
        _ => None,
    });
    let parts: Vec<String> = up.map(Some).chain(down).collect::<Option<_>>()?;
    Some(if parts.is_empty() { ".".to_owned() } else { parts.join("/") })
}
