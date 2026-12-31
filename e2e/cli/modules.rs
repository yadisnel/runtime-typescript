//! `rt module new` in a new project: the module that it writes, with each template, has nothing wrong.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;

use rt_e2e::toolchain::{Toolchain, done};

/// The options that choose each template.
const TEMPLATES: [&str; 2] = ["", "--template plain"];
/// What has to find nothing, in the module and in the workspace that has it.
const CHECKS: [&str; 5] =
    ["check --deny-warnings", "check --boundaries", "fmt --check", "lint --deny-warnings", "test"];

#[test]
fn a_new_module_has_nothing_wrong() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(place);
    let folder = place.join("modules");
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder of the last run");
    }
    fs::create_dir_all(&folder).expect("a folder");
    let rt = |at: &Path, line: &str| {
        let output = done(toolchain.rt().args(line.split_whitespace()).current_dir(at));
        [output.stdout, output.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).concat()
    };
    for (number, template) in TEMPLATES.into_iter().enumerate() {
        let name = format!("site{number}");
        rt(&folder, &format!("new {name} --no-git"));
        let project = folder.join(name);
        rt(&project, &format!("module new payments {template}"));
        let module = project.join("modules/payments");
        assert!(module.join("rt.toml").is_file(), "{template}");
        for at in [&module, &project] {
            for line in CHECKS {
                let said = rt(at, line);
                assert!(!said.contains("warning["), "{template}: rt {line} in {}: {said}", at.display());
                assert!(
                    line != "test" || !said.contains("0 passed"),
                    "{template}: no test of {}: {said}",
                    at.display()
                );
            }
        }
    }
}
