//! Each project of `examples/` has nothing wrong and builds for both targets (065 FR-002).

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use rt_e2e::toolchain::{Toolchain, done, root};
use rt_names::{LINUX_ARM64, LINUX_X64};

const CHECKS: [&str; 4] = ["check --deny-warnings", "check --security", "fmt --check", "lint --deny-warnings"];

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| {
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    for target in [LINUX_ARM64, LINUX_X64] {
        toolchain.add(target);
    }
    toolchain
});

/// The names of the folders of `examples/` that are projects.
fn names() -> Vec<String> {
    let entries = fs::read_dir(root().join("examples")).expect("the examples");
    let folders = entries.map(|entry| entry.expect("an entry").path()).filter(|path| path.join("rt.toml").is_file());
    let name = |path: PathBuf| path.file_name().and_then(|name| name.to_str()).expect("a name").to_owned();
    let mut names: Vec<String> = folders.map(name).collect();
    names.sort_unstable();
    names
}

fn rt(project: &Path, line: &str) {
    done(TOOLCHAIN.rt().args(line.split_whitespace()).current_dir(project));
}

/// Whether a project has a file of tests in `folder` or under it.
fn has_tests(folder: &Path) -> bool {
    let entries = fs::read_dir(folder).expect("a folder").map(|entry| entry.expect("an entry").path());
    entries
        .into_iter()
        .any(|path| if path.is_dir() { has_tests(&path) } else { path.to_string_lossy().ends_with(".test.ts") })
}

// covers 065/FR-002
#[test]
fn each_example_has_nothing_wrong_and_builds_for_both_targets() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("examples");
    let names = names();
    assert!(names.len() >= 3, "{names:?}");
    for name in names {
        let built = TOOLCHAIN.example(&name, &folder);
        let project = built.ancestors().nth(2).expect("the folder of the project");
        for line in CHECKS {
            rt(project, line);
        }
        assert!(has_tests(project), "{name} has no tests");
        rt(project, "test");
        for target in [LINUX_ARM64, LINUX_X64] {
            rt(project, &format!("build --target {} --out {}", target.name, target.name));
            assert!(project.join(target.name).join(&name).is_file(), "{name} for {}", target.name);
        }
    }
}
