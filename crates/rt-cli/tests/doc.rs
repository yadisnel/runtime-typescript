//! `rt doc` as a program.

mod support;

use std::fs;

use support::{Project, Ran};

const MODULE: &str = "/** Half of a number. */\nexport function half(n: number): number {\n  return n / 2;\n}\n";

fn library() -> Project {
    let project = Project::new(&[("src/mod.ts", MODULE)]);
    project.write("rt.toml", format!("{}\n[package.exports]\n\".\" = \"src/mod.ts\"\n", support::MANIFEST).as_bytes());
    project
}

fn names(project: &Project, folder: &str) -> Vec<String> {
    let entries = fs::read_dir(project.0.join(folder)).expect("the folder");
    let mut names: Vec<String> =
        entries.map(|entry| entry.expect("an entry").file_name().into_string().expect("UTF-8")).collect();
    names.sort();
    names
}

#[test]
fn the_pages_go_to_the_folder_that_is_asked_for() {
    let project = library();
    let ran = project.rt("doc");
    assert!(ran.code == 0 && ran.err.starts_with("documentation of 1 module in "), "{}", ran.err);
    let pages = ["app.html", "index.html", "search.js", "style.css"];
    assert_eq!(names(&project, ".rt/doc"), pages);
    assert_eq!(project.rt("doc --out site").code, 0);
    assert_eq!(names(&project, "site"), pages);
}

#[test]
fn the_json_is_printed_or_written() {
    let project = library();
    let ran = project.rt("doc --json");
    assert!(ran.out.starts_with("{\"name\":\"app\",\"version\":\"1.0.0\"") && ran.out.contains("Half of a number."));
    assert_eq!(project.rt("doc --json --out site").code, 0);
    assert_eq!(fs::read_to_string(project.0.join("site/doc.json")).expect("the file"), ran.out);
}

#[test]
fn an_agent_gets_its_two_files() {
    let project = library();
    assert_eq!(project.rt("doc --llms --out site").code, 0);
    assert_eq!(names(&project, "site"), ["llms-full.txt", "llms.txt"]);
}

#[test]
fn a_project_that_exports_nothing_has_no_documentation() {
    let project = Project::app(&[("src/main.ts", "console.log(1);\n")]);
    assert_eq!(project.rt("doc"), Ran::new(1, "", "error: the project exports nothing to document\n"));
}

#[test]
fn an_export_without_a_comment_is_told() {
    let project = library();
    project.write("src/mod.ts", b"export const one = 1;\n");
    let ran = project.rt("doc --json");
    assert_eq!((ran.code, ran.err.as_str()), (0, "warning: src/mod.ts:1: `one` has no documentation\n"));
}
