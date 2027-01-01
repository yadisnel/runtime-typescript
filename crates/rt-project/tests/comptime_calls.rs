//! The calls of `comptime` that are wrong are told wherever the code names it, also with an escape in its name, and a
//! comment that names it is no call.

use rt_project::analysis::analyse;
use rt_project::pool::{Threads, deep};
use rt_project::{manifest, project};
use rtc_resolve::provider::MemoryProvider;

const MANIFEST: &str = "[package]\nname = \"p\"\nversion = \"0.1.0\"\n";

/// The code and the message of each diagnostic of a program of this module.
fn found(text: &str) -> Vec<(String, String)> {
    let mut provider = MemoryProvider::default();
    provider.insert_file("/p/src/main.ts", text.as_bytes().to_vec());
    let manifest = manifest::read(MANIFEST, 0).expect("a right manifest");
    let project = project::Project { folder: "/p".into(), manifest };
    let analysis = deep(|| analyse(&project, &[], Threads(1), &provider)).expect("a project");
    analysis.found.iter().map(|one| (one.code.to_string(), one.message.clone())).collect()
}

/// A program that gives `comptime`, written as `name`, a closure with a variable of a function.
fn program(name: &str) -> String {
    format!(
        "function of(size: number): number {{\n  return {name}(() => size + 1);\n}}\nconsole.log(of(Date.now()));\n"
    )
}

#[test]
fn a_closure_of_comptime_with_a_variable_is_told() {
    let expected = [("comptime::capture".to_owned(), "the build does not know the value of `size`".to_owned())];
    assert_eq!(found(&program("comptime")), expected);
    assert_eq!(found(&program("compt\\u0069me")), expected);
}

#[test]
fn a_comment_about_comptime_is_no_call() {
    let text = "// What `comptime` does is of no interest here: compt\\u0069me.\nconsole.log(Date.now());\n";
    assert_eq!(found(text), []);
}
