//! `rt run` until it leaves the process to the script. The executable of the test does nothing: `e2e/` runs
//! real ones, on Linux.

mod support;
mod toolchain;

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::SystemTime;

use support::{Project, Ran};
use toolchain::install;

const SCRIPT: &str = "import { one } from \"./one\";\nconst two = await Promise.resolve(one + one);\nexport { two };\n";
const ONE: &str = "export const one = 1;\n";

/// What `rt run` prints. How the process ends is of the executable.
fn printed(project: &Project, line: &str) -> String {
    let mut command = Command::new(project.0.join("toolchain/bin/rt"));
    command.args(line.split_whitespace()).current_dir(&project.0);
    let output = command.env("XDG_CACHE_HOME", project.0.join("user-cache")).output().expect("rt runs");
    String::from_utf8(output.stderr).expect("UTF-8")
}

/// The only executable of a folder of scripts, and when it was written.
fn executable(project: &Project, cache: &str, name: &str) -> (PathBuf, SystemTime) {
    let folder = project.0.join(cache).join("run");
    let mut found: Vec<PathBuf> =
        fs::read_dir(folder).expect("the scripts").map(|entry| entry.expect("an entry").path().join(name)).collect();
    assert_eq!(found.len(), 1, "{found:?}");
    let path = found.remove(0);
    let changed = fs::metadata(&path).and_then(|about| about.modified()).expect("the executable");
    (path, changed)
}

#[test]
fn a_script_is_compiled_when_it_changes() {
    let project = Project::new(&[("jobs/clean.ts", SCRIPT), ("jobs/one.ts", ONE)]);
    install(&project);
    let run = || printed(&project, "run jobs/clean.ts -- --all");
    let first = run();
    assert!(!first.contains("error["), "{first}");
    let made = executable(&project, "user-cache/rt/scripts", "clean");
    run();
    assert_eq!(executable(&project, "user-cache/rt/scripts", "clean"), made);
    assert!(!project.0.join("jobs/.rt").exists());
    project.write("jobs/one.ts", b"export const one = 2;\n");
    run();
    assert_ne!(executable(&project, "user-cache/rt/scripts", "clean"), made);
}

#[test]
fn a_script_of_a_project_uses_its_cache() {
    let project = Project::app(&[("scripts/seed.ts", SCRIPT), ("scripts/one.ts", ONE), ("src/main.ts", "wrong(")]);
    install(&project);
    let said = printed(&project, "run scripts/seed.ts");
    assert!(!said.contains("error["), "{said}");
    executable(&project, ".rt/cache", "app");
    assert!(!project.0.join("user-cache/rt/scripts").exists());
}

#[test]
fn what_is_wrong_in_a_script_is_told_and_nothing_runs() {
    let project = Project::new(&[
        ("wrong.ts", "import { late } from \"./late\";\nconst text: string = late;\n"),
        ("late.ts", "export const late: number = await Promise.resolve(1);\n"),
    ]);
    let ran = project.rt("run wrong.ts");
    assert_eq!(ran.code, 1, "{}", ran.err);
    // Only the script itself may wait at its top level.
    assert!(ran.err.contains("strict::top-level-await") && ran.err.contains("late.ts:1"), "{}", ran.err);
    assert!(ran.err.contains("type::not-assignable") && ran.err.contains("2 errors"), "{}", ran.err);
}

#[test]
fn a_path_that_is_no_script_is_a_usage_error() {
    let project = Project::new(&[("types.d.ts", ""), ("types.d.mts", ""), ("data.json", "{}")]);
    let usage = |message: &str| Ran::new(2, "", &format!("error: {message}\n\nSee `rt help run`.\n"));
    assert_eq!(project.rt("run"), usage("`rt run` needs the path of a script"));
    assert_eq!(project.rt("run data.json"), usage("`data.json` is not a TypeScript program"));
    assert_eq!(project.rt("run types.d.ts"), usage("`types.d.ts` is not a TypeScript program"));
    assert_eq!(project.rt("run types.d.mts"), usage("`types.d.mts` is not a TypeScript program"));
    assert_eq!(project.rt("run gone.ts"), usage("cannot read `gone.ts`: No such file or directory (os error 2)"));
}

#[test]
fn a_script_outside_the_project_that_is_given_does_not_run() {
    let project = Project::new(&[("app/rt.toml", support::MANIFEST), ("other.ts", ONE)]);
    let ran = project.rt("run other.ts --manifest-path app/rt.toml");
    assert_eq!(ran.code, 2, "{}", ran.err);
    assert!(ran.err.contains("is not in the project"), "{}", ran.err);
}
