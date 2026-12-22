//! Each rewrite of a diagnostic, made in the program that has it, leaves a program without that diagnostic (016
//! SC-002): over the wrong examples of the catalogue and the rejected programs of the strict suite. A program whose
//! rewrite only moves the error, such as an `any` that is read, leaves the errors of the new text.

use std::collections::BTreeSet;
use std::path::Path;

use rtc_diag::examples::examples;
use rtc_diag::fix::apply;
use rtc_diag::{Code, Diagnostic, Edit, Source, Span};
use rtc_hints::rewrites::complete;

type Files = Vec<(String, String)>;

/// The codes of `contracts/rewrites.md`.
const WITH_REWRITE: [Code; 7] = [
    Code::StrictAnnexB,
    Code::StrictAny,
    Code::StrictForIn,
    Code::StrictLooseEquality,
    Code::StrictRequire,
    Code::StrictThrowNonError,
    Code::StrictVar,
];

fn checked(files: &Files) -> Vec<Diagnostic> {
    let input: Vec<rtc_types::File<'_>> = files
        .iter()
        .map(|(path, text)| rtc_types::File { name: path.strip_prefix("src/").unwrap_or(path), text })
        .collect();
    let sources: Vec<Source> = files.iter().map(|(path, text)| Source::project(path, text)).collect();
    let found = rtc_types::check(&input).diagnostics.into_iter().filter_map(|d| {
        let span = Span { file: d.file, start: d.start, end: d.end };
        Some(Code::from_name(d.code)?.diagnostic(d.message).at(span, d.label))
    });
    complete(found.collect(), &sources)
}

/// The files with every rewrite of a code made.
fn rewritten(files: &Files, code: Code) -> Option<Files> {
    let edits: Vec<Edit> = checked(files).into_iter().filter(|d| d.code == code.name()).flat_map(|d| d.edits).collect();
    let of = |file: usize| edits.iter().filter(|e| e.span.file == file).cloned().collect::<Vec<Edit>>();
    let made = files.iter().enumerate().map(|(i, (path, text))| {
        (path.clone(), apply(text, &of(i)).expect("the rewrites of a program do not meet").text)
    });
    if edits.is_empty() { None } else { Some(made.collect()) }
}

/// The programs that show each code: the wrong example of its page and its program of the strict suite.
fn programs(code: Code) -> Vec<Files> {
    let name = code.name().strip_prefix("strict::").expect("a strict code");
    let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("strict/rejected").join(format!("{name}.ts"));
    let text = std::fs::read_to_string(&suite).expect("the program of the suite");
    let wrong = examples(code.page()).into_iter().filter(|e| e.wrong).map(|e| e.files);
    wrong.chain([vec![("src/main.ts".to_owned(), text)]]).collect()
}

fn on_a_deep_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let thread = std::thread::Builder::new().stack_size(rtc_syntax::parse::PARSER_STACK).spawn(work);
    thread.expect("a thread").join().expect("no panic")
}

#[test]
fn a_rewrite_leaves_no_diagnostic_of_its_code() {
    let failures = on_a_deep_stack(|| {
        let mut failures = Vec::new();
        for (code, files) in WITH_REWRITE.into_iter().flat_map(|c| programs(c).into_iter().map(move |p| (c, p))) {
            let Some(fixed) = rewritten(&files, code) else {
                failures.push(format!("{}: no rewrite in {files:?}", code.name()));
                continue;
            };
            let left: Vec<&str> = checked(&fixed).iter().map(|d| d.code).collect();
            if left.contains(&code.name()) {
                failures.push(format!("{}: {left:?} in {fixed:?}", code.name()));
            }
        }
        failures
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_contract_lists_every_code_with_a_rewrite() {
    let contract = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../specs/016-diagnostics/contracts/rewrites.md");
    let text = std::fs::read_to_string(contract).expect("the contract");
    let rows = text.lines().filter_map(|line| line.strip_prefix("| `")?.split('`').next().map(str::to_owned));
    let expected: BTreeSet<String> = WITH_REWRITE.iter().map(|code| code.name().to_owned()).collect();
    assert_eq!(rows.collect::<BTreeSet<String>>(), expected);
}
