//! `cargo xtask tsc-agree`: the harness cases, the findings of the official compiler, the
//! comparison with rt's checker, the selection of the conformance tests and the verdict on each corpus.

use std::collections::BTreeSet;

use xtask::temp::TempDir;
use xtask::tsc_agree::{
    Case, Comparison, Corpus, Finding, Known, Outcome, compare, differences, evaluate, expected_text, parse_tsc_output,
    report_tsv, select, selection_tsv, split_harness,
};

fn finding(file: &str, line: u32, column: u32, code: u32) -> Finding {
    Finding { file: file.to_owned(), line, column, code }
}

#[test]
fn a_harness_case_splits_into_its_files_and_options() {
    let text = "// @strict: true\n// @filename: a.ts\nexport const x = 1;\n// @filename: b.ts\nimport { x } from \"./a\";\nx;\n";
    let case = split_harness("two", text);
    assert_eq!(case.name, "two");
    assert_eq!(case.options, vec![("strict".to_owned(), "true".to_owned())]);
    let names: Vec<&str> = case.files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["a.ts", "b.ts"]);
    assert_eq!(case.files[1].1, "import { x } from \"./a\";\nx;\n");
}

#[test]
fn a_case_without_file_names_is_one_file_named_after_it() {
    let case = split_harness("single", "// @target: ES2024\nconst n: number = 1;\n");
    assert_eq!(case.files, vec![("single.ts".to_owned(), "const n: number = 1;\n".to_owned())]);
    assert_eq!(case.options, vec![("target".to_owned(), "ES2024".to_owned())]);
}

#[test]
fn the_official_findings_are_read_from_its_output() {
    let output = "src/a.ts(3,5): error TS2322: Type 'string' is not assignable to type 'number'.\n  The detail goes on.\n\
                  src/dir/b.ts(10,12): error TS2304: Cannot find name 'y'.\n\nFound 2 errors in 2 files.\n";
    assert_eq!(parse_tsc_output(output), vec![finding("a.ts", 3, 5, 2322), finding("dir/b.ts", 10, 12, 2304)]);
    assert!(parse_tsc_output("error TS5058: The specified path does not exist.\n").is_empty());
}

#[test]
fn the_comparison_names_a_false_acceptance_and_a_position_difference() {
    let at = |line| vec![finding("a.ts", line, 1, 2322)];
    assert_eq!(compare(&[], &[]), Outcome::Agree);
    assert_eq!(compare(&at(1), &at(1)), Outcome::Agree);
    // The codes may differ: rt names the family, the positions must agree.
    assert_eq!(compare(&at(1), &[finding("a.ts", 1, 1, 2345)]), Outcome::Agree);
    assert_eq!(compare(&at(1), &[]), Outcome::FalseAcceptance);
    assert_eq!(compare(&at(1), &at(2)), Outcome::Positions);
    assert_eq!(compare(&[], &at(2)), Outcome::Positions);
}

fn case(files: &[(&str, &str)], options: &[(&str, &str)]) -> Case {
    Case {
        name: "c".to_owned(),
        files: files.iter().map(|(n, t)| ((*n).to_owned(), (*t).to_owned())).collect(),
        options: options.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
    }
}

#[test]
fn the_selection_keeps_a_case_inside_the_subset_and_names_why_it_drops_another() {
    assert_eq!(select(&case(&[("a.ts", "const n: number = 1;\n")], &[("strict", "true")])), Ok(()));
    let reason = |files: &[(&str, &str)], options: &[(&str, &str)]| select(&case(files, options)).unwrap_err();
    // Both checkers run with rt's tsconfig.json, so a harness option changes neither.
    assert_eq!(select(&case(&[("a.ts", "let n = 1;\n")], &[("target", "es5")])), Ok(()));
    // The JSX of the official tests is React's; rt's is rt:ui.
    assert_eq!(reason(&[("a.tsx", "const e = <div />;\n")], &[]), "file a.tsx");
    assert_eq!(reason(&[("a.ts", "let n: any = 1;\n")], &[]), "construct any");
    assert_eq!(reason(&[("a.ts", "var n = 1;\n")], &[]), "construct var");
    assert_eq!(reason(&[("a.ts", "namespace N {}\n")], &[]), "construct namespace");
    assert_eq!(reason(&[("a.ts", "type M = { [k: string]: number };\n")], &[]), "construct index signature");
    assert_eq!(reason(&[("a.js", "const n = 1;\n")], &[]), "file a.js");
    assert_eq!(reason(&[("a.ts", "const = ;\n")], &[]), "syntax a.ts");
    assert_eq!(
        reason(&[("a.ts", "/// <reference path=\"b.ts\" />\nconst n = 1;\n")], &[]),
        "construct triple-slash directive"
    );
    // A word inside a string or a comment is no construct.
    assert_eq!(select(&case(&[("a.ts", "// any var\nconst s = \"any\";\n")], &[])), Ok(()));
}

#[test]
fn the_selection_file_lists_each_case_with_its_verdict() {
    let rows = vec![("b".to_owned(), Err("construct any".to_owned())), ("a".to_owned(), Ok(()))];
    assert_eq!(selection_tsv(&rows), "a\tkept\nb\texcluded: construct any\n");
}

#[test]
fn the_rt_corpus_allows_no_difference_and_the_conformance_corpus_one_per_cent() {
    let results = |outcomes: &[Outcome]| -> Vec<(String, Outcome)> {
        outcomes.iter().enumerate().map(|(i, o)| (format!("case{i}"), *o)).collect()
    };
    let none = Known::default();
    assert!(evaluate(Corpus::Rt, &results(&[Outcome::Agree, Outcome::Agree]), &none).is_ok());
    assert!(evaluate(Corpus::Rt, &results(&[Outcome::Agree, Outcome::Positions]), &none).is_err());
    let mut many = vec![Outcome::Agree; 199];
    many.push(Outcome::Positions);
    let open = |cases: &[&str]| Known { open: names(cases), ..Known::default() };
    let known = open(&["case199"]);
    assert!(evaluate(Corpus::Conformance, &results(&many), &known).is_ok(), "one difference in 200 is under 1 %");
    many[0] = Outcome::Positions;
    many[1] = Outcome::Positions;
    let known = open(&["case0", "case1", "case199"]);
    let report = evaluate(Corpus::Conformance, &results(&many), &known).unwrap_err();
    assert!(report.contains("3 of 200"), "{report}");
    // A false acceptance fails both corpora, listed or not.
    let known = Known { decided: names(&["case0"]), ..Known::default() };
    assert!(evaluate(Corpus::Conformance, &results(&[Outcome::FalseAcceptance]), &known).is_err());
    // A position that differs by a decision does not count.
    let mut listed = vec![Outcome::Agree; 50];
    listed[0] = Outcome::Positions;
    assert!(evaluate(Corpus::Conformance, &results(&listed), &known).is_ok());
}

fn names(cases: &[&str]) -> BTreeSet<String> {
    cases.iter().map(|case| (*case).to_owned()).collect()
}

#[test]
fn a_difference_without_a_row_and_a_row_without_a_difference_fail_the_conformance_corpus() {
    let mut results: Vec<(String, Outcome)> = (0..200).map(|at| (format!("case{at}"), Outcome::Agree)).collect();
    results[7].1 = Outcome::Positions;
    let report = evaluate(Corpus::Conformance, &results, &Known::default()).unwrap_err();
    assert!(report.contains("no row in known-differences.md: case7"), "{report}");
    let known = Known { decided: names(&["case8"]), open: names(&["case7"]) };
    let report = evaluate(Corpus::Conformance, &results, &known).unwrap_err();
    assert!(report.contains("a row for a case that agrees: case8"), "{report}");
    // A run of a few cases says nothing of the others.
    let known = Known { decided: names(&["elsewhere"]), open: names(&["case7"]) };
    assert!(evaluate(Corpus::Conformance, &results, &known).is_ok());
}

#[test]
fn the_conformance_cases_are_the_typescript_files_under_the_two_folders() {
    let root = TempDir::new("conformance").expect("a folder");
    let write = |path: &str, text: &str| {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("folders");
        std::fs::write(file, text).expect("a file");
    };
    write("tests/cases/conformance/types/a.ts", "const n: number = 1;\n");
    write("tests/cases/compiler/b.ts", "// @target: es5\nconst e = 1;\n");
    write("tests/cases/compiler/readme.md", "not a test\n");
    write("tests/cases/fourslash/c.ts", "not selected\n");
    let cases = xtask::tsc_agree::conformance_cases(&root).expect("the cases");
    let names: Vec<&str> = cases.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["compiler/b", "conformance/types/a"]);
    assert_eq!(cases[0].options, vec![("target".to_owned(), "es5".to_owned())]);
    let out = root.join("selection.tsv");
    let kept = xtask::tsc_agree::write_selection(&cases, &out).expect("written");
    assert_eq!(kept, 2);
    assert_eq!(std::fs::read_to_string(&out).expect("the selection"), "compiler/b\tkept\nconformance/types/a\tkept\n");
}

#[test]
fn rt_findings_carry_the_official_position_and_number() {
    let case = split_harness("wrong", "const s = \"é\";\nconst n: number = s;\nexport { n };\n");
    let findings = xtask::tsc_agree::rt_findings(&case);
    assert_eq!(findings, vec![finding("wrong.ts", 2, 7, 2322)]);
}

#[test]
fn a_file_named_from_the_root_is_named_as_the_official_compiler_names_it() {
    let case = split_harness("rooted", "// @filename: /a.ts\nexport const n: number = \"x\";\n");
    let findings = xtask::tsc_agree::rt_findings(&case);
    assert_eq!(findings, vec![finding("a.ts", 1, 14, 2322)]);
}

#[test]
fn the_rt_corpus_is_every_program_under_its_folder() {
    let root = TempDir::new("types-corpus").expect("a folder");
    let m0 = root.join("m0");
    std::fs::create_dir_all(&m0).expect("folders");
    std::fs::write(m0.join("a.ts"), "const n: number = 1;\n").expect("a program");
    std::fs::write(m0.join("a.expected"), "").expect("its expectation");
    let cases = xtask::tsc_agree::rt_cases(&root).expect("the cases");
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].name, "m0/a");
    assert_eq!(cases[0].files, vec![("a.ts".to_owned(), "const n: number = 1;\n".to_owned())]);
}

#[test]
fn known_differences_are_the_names_listed_in_the_document() {
    let text = "# Known differences\n\n## By a decision\n\n| Test | Cause |\n| --- | --- |\n| `compiler/a` | why |\n\n\
                ## Defects of the checker\n\n| Test | Cause |\n| --- | --- |\n| `conformance/b` | why |\n";
    let known = xtask::tsc_agree::known_differences(text);
    assert_eq!(known, Known { decided: names(&["compiler/a"]), open: names(&["conformance/b"]) });
}

#[test]
fn a_known_difference_is_let_through_in_the_rt_corpus_and_another_one_is_not() {
    let known = xtask::tsc_agree::known_differences("| `m1/a` | why |\n");
    let of = |name: &str, outcome| vec![(name.to_owned(), outcome)];
    let verdict = |results: &[_]| evaluate(Corpus::Rt, results, &known);
    assert!(verdict(&of("m1/a", Outcome::Positions)).is_ok());
    assert!(verdict(&of("m1/b", Outcome::Positions)).is_err());
    let open = Known { open: names(&["m1/a"]), ..Known::default() };
    assert!(evaluate(Corpus::Rt, &of("m1/a", Outcome::Positions), &open).is_err(), "a defect is no excuse here");
    assert!(verdict(&of("m1/a", Outcome::FalseAcceptance)).is_err());
}

#[test]
fn a_file_named_from_the_root_or_above_stays_inside_the_project() {
    assert_eq!(xtask::tsc_agree::inside("/proj/a.ts"), std::path::PathBuf::from("proj/a.ts"));
    assert_eq!(xtask::tsc_agree::inside("../b/./c.ts"), std::path::PathBuf::from("b/c.ts"));
}

#[test]
fn a_file_of_the_standard_library_goes_where_the_paths_of_the_project_find_it() {
    // `rt:ui/jsx-runtime.d.ts` is what `jsxImportSource: "rt:ui"` imports; the project's `paths` send `rt:*` to
    // `.rt/types/rt/*`, where the driver places the standard library's declarations.
    let project = std::path::Path::new("/p");
    assert_eq!(
        xtask::tsc_agree::project_path(project, "rt:ui/jsx-runtime.d.ts"),
        std::path::PathBuf::from("/p/.rt/types/rt/ui/jsx-runtime.d.ts")
    );
    assert_eq!(xtask::tsc_agree::project_path(project, "main.tsx"), std::path::PathBuf::from("/p/src/main.tsx"));
    assert_eq!(xtask::tsc_agree::project_path(project, "../x.ts"), std::path::PathBuf::from("/p/src/x.ts"));
}

#[test]
fn the_report_names_what_each_checker_alone_finds() {
    let official = [finding("a.ts", 1, 1, 2322), finding("a.ts", 2, 1, 2304), finding("a.ts", 2, 1, 2304)];
    let rt = [finding("a.ts", 1, 1, 2345), finding("b.ts", 3, 4, 2339)];
    let differing = differences(&official, &rt);
    let expected = Comparison {
        outcome: Outcome::Positions,
        missing: vec![finding("a.ts", 2, 1, 2304)],
        extra: vec![finding("b.ts", 3, 4, 2339)],
    };
    assert_eq!(differing, expected);
    let results = [
        ("m/agrees".to_owned(), differences(&rt, &rt)),
        ("m/accepted".to_owned(), differences(&rt[1..], &[])),
        ("m/differs".to_owned(), differing),
    ];
    let report = "accepted\tm/accepted\tb.ts:3:4 TS2339\t\npositions\tm/differs\ta.ts:2:1 TS2304\tb.ts:3:4 TS2339\n";
    assert_eq!(report_tsv(&results), report);
}

#[test]
fn the_expected_file_names_the_files_of_a_program_with_several() {
    let found = [finding("b.ts", 2, 1, 2304), finding("a.ts", 1, 1, 2322)];
    let several = split_harness("two", "// @filename: a.ts\nx;\n// @filename: b.ts\ny;\n");
    assert_eq!(expected_text(&several, &found), "a.ts:1:1 TS2322\nb.ts:2:1 TS2304\n");
    assert_eq!(expected_text(&split_harness("one", "x;\n"), &found[1..]), "1:1 TS2322\n");
}

#[test]
fn the_workers_are_those_of_the_limit_or_one_per_core() {
    assert_eq!(xtask::tsc_agree::workers(Some("3"), 8), 3);
    for no_limit in [None, Some("0"), Some("many")] {
        assert_eq!(xtask::tsc_agree::workers(no_limit, 8), 8);
    }
}
