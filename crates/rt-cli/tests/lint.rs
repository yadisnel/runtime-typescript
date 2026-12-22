//! `rt lint` over projects on disk (063 FR-001, FR-003, FR-004).

mod support;

use std::fs;

use support::{Project, Ran};

const MAIN: (&str, &str) = ("src/main.ts", "import { one } from \"./one\";\n\nconsole.log(one);\n");

fn read(project: &Project, path: &str) -> String {
    fs::read_to_string(project.0.join(path)).expect("the file")
}

#[test]
fn a_project_with_nothing_to_say() {
    let project = Project::app(&[MAIN, ("src/one.ts", "export const one = 1;\n")]);
    assert_eq!(project.rt("lint"), Ran::new(0, "", "linted 2 modules: nothing found\n"));
    assert_eq!(project.rt("lint --quiet"), Ran::new(0, "", ""));
    assert_eq!(project.rt("lint --fix"), Ran::new(0, "", "there is nothing to rewrite\n"));
}

#[test]
fn a_warning_fails_only_when_asked() {
    let project = Project::app(&[MAIN, ("src/one.ts", "export const one = 1;\nexport const two = 2;\n")]);
    let ran = project.rt("lint");
    assert_eq!((ran.code, ran.out.as_str()), (0, ""));
    assert!(ran.err.starts_with("warning[lint::unused-export]"), "{}", ran.err);
    assert!(ran.err.contains(" --> src/one.ts:2:14") && ran.err.ends_with("1 warning\n"), "{}", ran.err);
    assert_eq!(project.rt("lint --deny-warnings").code, 1);
    assert_eq!(project.rt("lint --quiet"), Ran::new(0, "", ""));
    let ran = project.rt("lint src/one.ts");
    assert_eq!(ran.err, project.rt("lint").err, "the other modules still say what they import");
    assert_eq!(project.rt("lint src/main.ts").err, "linted 1 module: nothing found\n");
    project.write("rt.toml", format!("{}\n[build]\ndeny_warnings = true\n", support::MANIFEST).as_bytes());
    assert_eq!(project.rt("lint").code, 1);
}

#[test]
fn what_a_package_exports_is_read_from_outside() {
    let shape = ("src/shape.ts", "export const one = 1;\nexport const two = 2;\n");
    let project = Project::app(&[("src/mod.ts", "export const zero = 0;\n"), shape]);
    assert_eq!(project.rt("lint --deny-warnings").err, "linted 1 module: nothing found\n");
    let exports = "[package.exports]\n\".\" = \"./src/mod.ts\"\n\"./shape\" = \"src/shape.ts\"\n";
    project.write("rt.toml", format!("{}\n{exports}", support::MANIFEST).as_bytes());
    assert_eq!(project.rt("lint --deny-warnings").err, "linted 2 modules: nothing found\n");
    project.write("rt.toml", format!("{}\n{}", support::MANIFEST, exports.replace("shape.ts", "gone.ts")).as_bytes());
    let ran = project.rt("lint");
    assert!(ran.code != 0 && ran.err.contains("src/gone.ts"), "{}", ran.err);
}

#[test]
fn an_error_of_the_types_is_shown_too() {
    let project = Project::app(&[("src/main.ts", "const n: number = \"1\";\nexport { n };\n// TODO\n")]);
    let ran = project.rt("lint");
    assert!(ran.code == 1 && ran.err.contains("error[type::") && ran.err.contains("error[lint::todo-comment]"));
    assert!(project.rt("lint --format json").out.contains("lint::todo-comment"));
    assert!(project.rt("lint --format sarif").out.contains("lint::todo-comment"));
    assert!(!project.rt("check").err.contains("lint::"), "`rt check` has no rules");
}

#[test]
fn a_module_that_does_not_parse_keeps_its_imports_unknown() {
    let project = Project::app(&[
        ("src/main.ts", "import \"./user\";\n"),
        ("src/user.ts", "import { one } from \"./one\";\nconst = one;\n"),
        ("src/one.ts", "export const one = 1;\n"),
    ]);
    project.write("src/main.ts", b"import \"./user\";\nimport \"./one\";\n");
    let ran = project.rt("lint");
    assert!(ran.code == 1 && !ran.err.contains("unused-export"), "{}", ran.err);
}

#[test]
fn the_fixes_are_made_until_none_is_left() {
    let project = Project::app(&[
        (
            "src/main.ts",
            "import { one, two } from \"./one\";\n\nasync function save(): Promise<void> {}\nsave();\nconsole.log(one);\n// TODO\n",
        ),
        ("src/one.ts", "var one = 1;\nexport const two = 2;\nexport { one };\n"),
    ]);
    let ran = project.rt("lint --fix");
    assert_eq!((ran.code, ran.out.as_str()), (1, ""));
    assert!(ran.err.ends_with("1 error, 1 warning\nmade 3 rewrites in 2 files\n"), "{}", ran.err);
    assert!(ran.err.contains("lint::todo-comment") && ran.err.contains("lint::unused-export"), "{}", ran.err);
    assert_eq!(
        read(&project, "src/main.ts"),
        "import { one } from \"./one\";\n\nasync function save(): Promise<void> {}\nawait save();\nconsole.log(one);\n// TODO\n"
    );
    assert_eq!(read(&project, "src/one.ts"), "let one = 1;\nexport const two = 2;\nexport { one };\n");
}

#[test]
fn fix_makes_the_rewrites_of_the_rules_and_leaves_their_findings_to_lint() {
    let project = Project::app(&[
        ("src/main.ts", "import { one } from \"./one\";\n// TODO\n"),
        ("src/one.ts", "export const one = 1;\n"),
    ]);
    assert_eq!(project.rt("fix"), Ran::new(0, "", "made 1 rewrite in 1 file\n"));
    assert_eq!(read(&project, "src/main.ts"), "// TODO\n");
    assert_eq!(project.rt("lint").code, 1);
}
