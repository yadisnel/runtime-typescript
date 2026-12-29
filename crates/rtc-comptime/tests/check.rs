//! What a call of `comptime` may take and give (015 T001, FR-001, FR-002): the programs of `crates/rtc-tests/comptime`.
//! A line with `// @error: capture <name>` or `// @error: not-serializable <path> <type>` has that problem, and every
//! other line has none.

mod support;

use std::path::{Path, PathBuf};

use rtc_analysis::model::Model;
use rtc_comptime::check::{Problem, Refused, captures, result};
use rtc_comptime::find::find;

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/comptime")
}

/// The problems of a program, each as the line it is in and the words of its comment.
fn problems(text: &str) -> Vec<(usize, String)> {
    let mut program = support::checked(text, |checked, _| checked.program);
    let model = Model::new(&program);
    let sites = find(&model);
    let mut found: Vec<Problem> = sites.iter().flat_map(|site| captures(&model, site, &sites)).collect();
    let results: Vec<_> = sites.iter().filter_map(|site| Some((site.node, site.result?))).collect();
    found.extend(results.into_iter().filter_map(|(node, ty)| result(&mut program, node, ty)));
    let line = |problem: &Problem| text[..problem.node.lo as usize - 1].matches('\n').count() + 1;
    let mut out: Vec<(usize, String)> = found.iter().map(|problem| (line(problem), words(&problem.refused))).collect();
    out.sort();
    out
}

fn words(refused: &Refused) -> String {
    match refused {
        Refused::Capture { name } => format!("capture `{}`", name.as_deref().unwrap_or_default()),
        Refused::NotSerializable { path, ty } => format!("not-serializable `{path}` {ty}"),
    }
}

/// The problems that the comments of a program say.
fn expected(text: &str) -> Vec<(usize, String)> {
    let said = |(at, line): (usize, &str)| Some((at + 1, line.split_once("// @error: ")?.1.to_owned()));
    text.lines().enumerate().filter_map(said).collect()
}

#[test]
fn each_program_has_the_problems_it_says() {
    let mut checked = 0;
    for entry in std::fs::read_dir(corpus()).expect("the corpus") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|extension| extension == "ts") {
            let text = std::fs::read_to_string(&path).expect("a program");
            assert_eq!(problems(&text), expected(&text), "{}", path.display());
            checked += 1;
        }
    }
    assert!(checked >= 5, "only {checked} programs");
}
