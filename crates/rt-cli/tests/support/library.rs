//! A project checked with the modules of `std/`. The declarations in `crates/rtc-tests/std/` are only what `habits.rs`
//! compares with the contracts: no program is checked with them.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use rt_project::analysis::{Analysis, analyse};
use rt_project::manifest;
use rt_project::pool::Threads;
use rt_project::project::Project;
use rtc_diag::{Diagnostic, Origin, Report, terminal};
use rtc_resolve::provider::MemoryProvider;

/// Without the metrics of a server, whose module would be in every program.
const MANIFEST: &str =
    "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[observability]\nmetrics = false\ntraces = false\n";

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The files of a folder and of the folders in it.
pub fn files_in(folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() { out.extend(files_in(&path)) } else { out.push(path) }
    }
    out.sort();
    out
}

/// The folders of `std/` that are no module, whose files the modules import.
fn shared_folders() -> Vec<String> {
    let folders = fs::read_dir(root().join("std")).expect("the library").map(|entry| entry.expect("a folder").path());
    let shared = folders.filter(|path| path.is_dir() && !path.join("mod.ts").is_file());
    shared.map(|path| path.file_name().expect("a name").to_string_lossy().into_owned()).collect()
}

/// The modules, by name.
pub fn modules() -> Vec<String> {
    let folders = fs::read_dir(root().join("std")).expect("the library").map(|entry| entry.expect("a folder").path());
    let modules = folders.filter(|path| path.join("mod.ts").is_file());
    let names: BTreeSet<String> =
        modules.map(|path| path.file_name().expect("a name").to_string_lossy().into_owned()).collect();
    names.into_iter().collect()
}

fn is_jsx(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|extension| extension == "tsx")
}

/// Checks the files of a project, by their path in it. The library is there for a project that imports one of its
/// modules or has a page, which the router renders with them: without it, what an example of the catalogue gives does not
/// change when the library grows.
pub fn check(files: &[(String, String)]) -> Analysis {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/p/{path}"), text.as_bytes().to_vec());
    }
    // The toolchain is the folder above the one of the program that runs, as for `rt` in its `bin/`.
    let program = std::env::current_exe().and_then(fs::canonicalize).expect("the program of the tests");
    let library = program.ancestors().nth(2).expect("the folder of the build").join("std");
    let names = modules();
    let is_imported = |name: &String| files.iter().any(|(_, text)| text.contains(&format!("\"rt:{name}\"")));
    let has_pages = files.iter().any(|(path, _)| path.starts_with("src/routes/") && is_jsx(path));
    let has_library = has_pages || names.iter().any(is_imported);
    let shared = shared_folders();
    for name in names.iter().chain(&shared).filter(|_| has_library) {
        let folder = root().join("std").join(name);
        for path in files_in(&folder) {
            let at = library.join(name).join(path.strip_prefix(&folder).expect("a file of the module"));
            provider.insert_file(&at.to_string_lossy(), fs::read(&path).expect("a file of the module"));
        }
    }
    let project = Project { folder: "/p".into(), manifest: manifest::read(MANIFEST, 0).expect("a right manifest") };
    analyse(&project, &[], Threads(1), &provider).expect("a project")
}

/// The diagnostics of the project's own files, and those of the library.
pub fn split(analysis: Analysis) -> (Vec<Diagnostic>, Vec<Diagnostic>, Vec<rtc_diag::Source>) {
    let Analysis { found, sources, .. } = analysis;
    let own = |d: &Diagnostic| d.primary.as_ref().is_none_or(|p| sources[p.span.file].origin == Origin::Project);
    let (own, library) = found.into_iter().partition(own);
    (own, library, sources)
}

/// The codes of the project's own diagnostics, and what `rt check` prints for them.
pub fn checked(files: &[(String, String)]) -> (Vec<&'static str>, String) {
    let (found, _, sources) = split(check(files));
    let codes = found.iter().map(|d| d.code).collect();
    (codes, terminal::render(&Report::new(found), &sources, false))
}
