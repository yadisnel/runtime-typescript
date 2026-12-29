//! `rt test` and `rt bench` until they have a program to run (055 FR-002, FR-009): `e2e/` runs real ones, on Linux.

mod support;

use support::{Project, Ran};

#[test]
fn a_project_without_tests_is_told() {
    let project = Project::app(&[("src/main.ts", "console.log(1);\n")]);
    assert_eq!(project.rt("test"), Ran::new(1, "", "error: there are no tests here\n"));
    assert_eq!(project.rt("bench"), Ran::new(1, "", "error: there are no benchmarks here\n"));
    assert_eq!(project.rt("test --doc"), Ran::new(1, "", "error: there are no examples here\n"));
}

#[test]
fn a_path_without_tests_is_an_error_of_use() {
    let project = Project::app(&[("src/main.ts", "console.log(1);\n"), ("tests/a.ts", "")]);
    let ran = project.rt("test src");
    assert_eq!((ran.code, ran.err.as_str()), (2, "error: cannot run `src`: it has no tests\n"));
    assert_eq!(project.rt("test other").code, 2);
}

#[test]
fn an_option_with_a_wrong_value_is_an_error_of_use() {
    let project = Project::app(&[("tests/a.ts", "")]);
    let wrong = "error: `--seed` takes a number from 1 to 1000000000, not `0`\n";
    assert_eq!(project.rt("test --seed 0"), Ran::new(2, "", wrong));
    let wrong = "error: `--save` takes a name of letters, digits, `-` and `_`, not `a/b`\n";
    assert_eq!(project.rt("bench --save a/b"), Ran::new(2, "", wrong));
}

#[test]
fn a_run_that_nobody_kept_cannot_be_compared() {
    let project = Project::app(&[("benches/a.bench.ts", "")]);
    let missing = "error: there is no run `old`: `rt bench --save old` keeps one\n";
    assert_eq!(project.rt("bench --compare old"), Ran::new(1, "", missing));
}

#[test]
fn an_error_of_a_test_is_a_diagnostic() {
    let project = Project::app(&[("tests/a.ts", "export const one: number = \"one\";\n")]);
    let ran = project.rt("test");
    assert!(ran.code == 1 && format!("{}{}", ran.out, ran.err).contains("tests/a.ts:1:"), "{ran:?}");
}
