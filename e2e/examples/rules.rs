//! The rules of accessibility of `rt lint`, with the fixtures of their crate in a project: each one tells the lines
//! that are wrong and nothing of the page that is mended. The application of the examples has nothing for them to tell.

#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use rt_e2e::toolchain::{Toolchain, copy_folder, root};

const FIXTURES: &str = "crates/rt-lint/tests/corpus";
const FAMILY: &str = "a11y-";

/// The names of the rules, from the folders of their fixtures.
fn rules() -> Vec<String> {
    let entries = fs::read_dir(root().join(FIXTURES)).expect("the fixtures");
    let names = entries.map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned());
    let mut names: Vec<String> = names.filter(|name| name.starts_with(FAMILY)).collect();
    names.sort_unstable();
    names
}

fn lint(toolchain: &Toolchain, project: &Path) -> (Output, String) {
    // No route of the project reaches the fixtures, so the folder that has them is named.
    let output = toolchain.rt().args(["lint", "src"]).current_dir(project).output().expect("rt runs");
    let said = [&output.stdout, &output.stderr].map(|bytes| String::from_utf8_lossy(bytes).into_owned()).concat();
    (output, said)
}

/// The places that `rt lint` tells of the rules of the family: the rule, the file and the line.
fn told(said: &str) -> BTreeSet<(String, String, usize)> {
    let mut found = BTreeSet::new();
    let mut rule = None;
    for line in said.lines() {
        if let Some((_, rest)) = line.split_once("[lint::") {
            rule = rest.split(']').next().filter(|name| name.starts_with(FAMILY)).map(str::to_owned);
        } else if let Some(place) = line.trim_start().strip_prefix("--> ") {
            let mut parts = place.split(':');
            if let (Some(rule), Some(file), Some(at)) = (rule.take(), parts.next(), parts.next()) {
                found.insert((rule, file.to_owned(), at.parse().expect("a line")));
            }
        }
    }
    found
}

/// The places that a fixture marks as wrong for its rule.
fn marked(rule: &str, file: &str, text: &str) -> Vec<(String, String, usize)> {
    let mark = format!("finds lint::{rule}");
    let lines = text.lines().zip(1..).filter(|(line, _)| line.contains(&mark));
    lines.map(|(_, at)| (rule.to_owned(), file.to_owned(), at)).collect()
}

#[test]
fn each_rule_of_accessibility_tells_what_is_wrong_and_nothing_else() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let project: PathBuf = folder.join("rules");
    let _ = fs::remove_dir_all(&project);
    fs::create_dir_all(project.join("src")).expect("the folder of the project");
    fs::write(project.join("rt.toml"), "[package]\nname = \"rules\"\nversion = \"0.1.0\"\n").expect("the manifest");
    let main = "export default { fetch: () => new Response(\"\") };\n";
    fs::write(project.join("src/main.ts"), main).expect("the program");
    let rules = rules();
    assert!(!rules.is_empty());
    let mut expected = BTreeSet::new();
    for rule in &rules {
        for kind in ["wrong", "right"] {
            let text = fs::read_to_string(root().join(format!("{FIXTURES}/{rule}/{kind}.tsx"))).expect("the fixture");
            let file = format!("src/{rule}-{kind}.tsx");
            fs::write(project.join(&file), &text).expect("the page");
            let places = marked(rule, &file, &text);
            assert_eq!(places.is_empty(), kind == "right", "{file}");
            expected.extend(places);
        }
    }
    let (_, said) = lint(&toolchain, &project);
    assert_eq!(told(&said), expected, "{said}");
}

#[test]
fn the_application_has_nothing_that_the_rules_tell() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let project = folder.join("rules-of-fullstack");
    let _ = fs::remove_dir_all(&project);
    copy_folder(&root().join("examples/fullstack"), &project);
    let (output, said) = lint(&toolchain, &project);
    assert!(output.status.success() && !said.contains("lint::"), "{said}");
}
