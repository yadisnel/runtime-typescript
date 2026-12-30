//! The examples of the comments of `std/` that say what they write (062 SC-004): each one is a program that has to write
//! it. Those that say nothing need a server, and `rt check` compiles them.

use std::path::{Path, PathBuf};

use rt_doc::examples::{library_import, told};
use rt_doc::package::Package;
use rt_project::project::Project;

/// What the arguments of the test call them.
const NAME: &str = "examples";
/// The folder of the programs, one for each back end.
const FOLDER: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/examples/", env!("CARGO_PKG_NAME"));

/// Whether the arguments of the test ask for them.
pub fn are_asked(names: &[String]) -> bool {
    names.is_empty() || names.iter().any(|name| name.contains(NAME))
}

/// Writes the programs and gives their files, each with its `.out` beside it.
pub fn files(root: &Path) -> Vec<PathBuf> {
    let folder = Path::new(FOLDER);
    // Those of the last time may be of examples that are not there any more.
    if folder.is_dir() {
        std::fs::remove_dir_all(folder).expect("the folder of the last time");
    }
    std::fs::create_dir_all(folder).expect("a folder for the examples");
    let library = root.join("../../std");
    let project = Project::find(&library, None).expect("the project of the library");
    let write = |path: &Path, text: &str| std::fs::write(path, text).expect("a file of an example");
    let of_library = told(&Package::of(&project, false), &|module| library_import(&library, module));
    let programs = of_library.iter().map(|example| {
        let path = folder.join(&example.name).with_extension("ts");
        // Every program of `rt` sees the types of its environment, also one that imports nothing.
        write(&path, &format!("// @environment\n{}", example.code));
        write(&path.with_extension("out"), &example.output);
        path
    });
    programs.collect()
}
