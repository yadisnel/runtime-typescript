//! What the server has before a program, in the tests of the program: `testServer` and the browsers get its files, and
//! the rules of `rt.toml` go before its routes.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use rt_e2e::toolchain::Toolchain;

const RULES: &str = r#"
[routing]
base_path = "/shop"
trailing_slash = "never"

[[redirects]]
source = "/old/:id"
destination = "/new/:id"
permanent = true

[[rewrites]]
source = "/start"
destination = "/"

[[rewrites]]
source = "/say/:word"
destination = "/echo?word=:word"
"#;

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| Toolchain::install(&folder("toolchain")));

fn folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("hydrated").join(name)
}

/// The project with some more settings, built in a folder of its own.
fn project(name: &str, settings: &str) -> PathBuf {
    let place = folder(name);
    let _ = fs::remove_dir_all(&place);
    let program = TOOLCHAIN.program_set("hydrated", &place, settings);
    program.ancestors().nth(2).expect("the folder of the project").to_path_buf()
}

/// Runs `rt` with `options` in `project`, whose three tests pass.
fn passes(project: &Path, options: &[&str]) {
    let output = TOOLCHAIN.rt().args(options).current_dir(project).output().expect("rt runs");
    let out = [&output.stdout, &output.stderr].map(|bytes| String::from_utf8_lossy(bytes).into_owned()).concat();
    assert_eq!(output.status.code(), Some(0), "{options:?}: {out}");
    assert!(out.contains("3 passed, 0 failed"), "{options:?}: {out}");
}

#[test]
fn the_tests_of_a_program_have_the_files_that_it_serves() {
    let project = project("files", "");
    passes(&project, &["test"]);
    // The program that counts what runs is another one, in a folder of its own.
    passes(&project, &["test", "--coverage"]);
}

#[test]
fn the_rules_of_a_project_go_before_the_routes_in_its_tests() {
    let project = project("rules", RULES);
    fs::write(project.join("tests/routes.test.ts"), include_str!("hydrated/routes.ts")).expect("the test of the rules");
    passes(&project, &["test", "tests/routes.test.ts"]);
}
