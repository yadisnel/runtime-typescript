//! A project of each template is right from the first moment, on both targets (040).

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use rt_e2e::toolchain::{Toolchain, done};
use rt_names::{LINUX_ARM64, LINUX_X64};

/// The templates of `rt new`.
const TEMPLATES: [&str; 3] = ["minimal", "api", "fullstack"];
/// The commands that find what is wrong in a project.
const CHECKS: [&str; 5] = ["check --deny-warnings", "check --security", "fmt --check", "lint --deny-warnings", "test"];

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| {
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    for target in [LINUX_ARM64, LINUX_X64] {
        toolchain.add(target);
    }
    toolchain
});

/// A new project of `template` in the folder `place`, and the folder of the project.
fn project(place: &str, template: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("projects").join(place);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder of the last run");
    }
    fs::create_dir_all(&folder).expect("a folder");
    done(TOOLCHAIN.rt().args(["new", "site", "--no-git", "--template", template]).current_dir(&folder));
    folder.join("site")
}

fn rt(project: &Path, line: &str) {
    done(TOOLCHAIN.rt().args(line.split_whitespace()).current_dir(project));
}

// covers 040/SC-002
#[test]
fn a_project_of_each_template_has_nothing_wrong() {
    for template in TEMPLATES {
        let project = project(template, template);
        for line in CHECKS {
            rt(&project, line);
        }
        for target in [LINUX_ARM64, LINUX_X64] {
            rt(&project, &format!("build --target {} --out {}", target.name, target.name));
            assert!(project.join(target.name).join("site").is_file(), "{template} for {}", target.name);
        }
    }
}

// covers 040/SC-002
#[test]
fn the_help_names_every_template() {
    let help = done(TOOLCHAIN.rt().args(["help", "new"])).stdout;
    let help = String::from_utf8(help).expect("a text");
    let line = help.lines().find(|line| line.contains("--template")).expect("the option of the templates");
    let (_, names) = line.rsplit_once(": ").expect("the names after a colon");
    assert_eq!(names.split(", ").collect::<Vec<_>>(), TEMPLATES);
}
