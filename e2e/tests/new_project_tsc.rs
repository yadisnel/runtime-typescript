//! The official compiler accepts a project of `rt new` that imports every module of the standard library, with the
//! declarations that `rt check` writes for editors (003 T014).

#![cfg(target_os = "linux")]

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rt_e2e::toolchain::{Toolchain, done, root};

/// The modules of the standard library, by name.
fn modules() -> Vec<String> {
    let entries = fs::read_dir(root().join("std")).expect("the standard library");
    let folders = entries.map(|entry| entry.expect("an entry").path()).filter(|path| path.join("mod.ts").is_file());
    let name = |path: PathBuf| path.file_name().and_then(|name| name.to_str()).expect("a name").to_owned();
    let mut names: Vec<String> = folders.map(name).collect();
    names.sort_unstable();
    names
}

/// The official compiler that `scripts/fetch-pinned.sh` pins, unpacked in `folder`.
fn official_compiler(folder: &Path) -> PathBuf {
    let mut fetch = Command::new(root().join("scripts/fetch-pinned.sh"));
    let archive = String::from_utf8(done(fetch.arg("typescript").arg(folder)).stdout).expect("a path");
    done(Command::new("tar").arg("-xzf").arg(archive.trim()).arg("-C").arg(folder));
    folder.join("package/lib/tsc")
}

// covers 003/FR-001, 003/FR-025
#[test]
fn the_official_compiler_accepts_a_new_project_with_every_module() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let work = folder.join("new-project");
    if work.exists() {
        fs::remove_dir_all(&work).expect("the project of the last run");
    }
    fs::create_dir_all(&work).expect("a folder");
    done(toolchain.rt().args(["new", "site"]).current_dir(&work));
    let project = work.join("site");

    let modules = modules();
    assert!(modules.len() >= 7, "{modules:?}");
    let mut text = String::new();
    for (index, module) in modules.iter().enumerate() {
        writeln!(text, "import * as module{index} from \"rt:{module}\";").expect("a text");
    }
    for index in 0..modules.len() {
        writeln!(text, "export type Exports{index} = typeof module{index};").expect("a text");
    }
    fs::write(project.join("src/every_module.ts"), text).expect("the program");
    done(toolchain.rt().arg("check").current_dir(&project));

    let compiler = official_compiler(&folder.join("typescript"));
    done(Command::new(compiler).args(["-p", ".", "--noEmit"]).current_dir(&project));
}
