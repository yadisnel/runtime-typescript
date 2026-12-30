//! What a class or an interface has from those of other files that no program can import.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rt_lsp::outline::What;

use crate::declared::Declared;
use crate::reader::{Exported, Reader};

/// What the modules of a project export: each declaration by its file and its name there.
pub(crate) type Named = HashSet<(PathBuf, String)>;

/// Reads what the modules of `files` export.
pub(crate) fn named<'f>(reader: &mut Reader, files: impl Iterator<Item = &'f PathBuf>) -> Named {
    let mut out = Named::new();
    for file in files {
        for (_, exported) in reader.exports(file) {
            note(exported, &mut out);
        }
    }
    out
}

fn note(exported: Exported, out: &mut Named) {
    match exported {
        Exported::Here { file, own, .. } => {
            out.insert((file, own));
        }
        Exported::Group(all) => all.into_iter().for_each(|(_, exported)| note(exported, out)),
        Exported::Outside { .. } => {}
    }
}

/// The members that `declared`, of `file`, has from what it extends and has no entry of its own, each with its file.
pub(crate) fn inherited(
    reader: &mut Reader,
    named: &Named,
    file: &Path,
    declared: &Declared,
) -> Vec<(PathBuf, Declared)> {
    let mut known: HashSet<String> = declared.members.iter().map(|member| member.name.clone()).collect();
    let mut seen = Named::new();
    let mut parents: Vec<(PathBuf, String)> =
        declared.parents.iter().map(|name| (file.to_owned(), name.clone())).collect();
    let mut out = Vec::new();
    while let Some((file, name)) = parents.pop() {
        let Some((file, parent)) = reader.parent(&file, &name) else { continue };
        let place = (file.clone(), parent.name.clone());
        if named.contains(&place) || !seen.insert(place) {
            continue;
        }
        parents.extend(parent.parents.iter().map(|name| (file.clone(), name.clone())));
        let is_value = matches!(declared.what, What::Const | What::Let | What::Var);
        let members = parent.members.into_iter().filter(|member| !(is_value && member.is_constructor()));
        let new = members.filter(|member| known.insert(member.name.clone()));
        out.extend(new.map(|member| (file.clone(), member)));
    }
    out
}
