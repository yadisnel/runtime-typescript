//! `rt fix` over projects on disk (016 FR-009).

mod support;

use std::fs;

use support::{MANIFEST, Project, Ran};

fn read(project: &Project, path: &str) -> String {
    fs::read_to_string(project.0.join(path)).expect("the file")
}

#[test]
fn the_rewrites_are_made_in_every_file_until_none_is_left() {
    let project = Project::app(&[
        ("src/main.ts", "import { total } from \"./total\";\nvar found: any = total({ a: 1 });\nexport { found };\n"),
        (
            "src/total.ts",
            "export function total(of: { a: number }): number {\n  var n = 0;\n  for (var key in of) {\n    if (key != \"b\") n += 1;\n  }\n  if (n == 0) throw \"empty\";\n  return n;\n}\n",
        ),
        ("src/unused.ts", "var a = 1;\n"),
    ]);
    assert_eq!(project.rt("fix"), Ran::new(0, "", "made 8 rewrites in 2 files\n"));
    assert_eq!(
        read(&project, "src/main.ts"),
        "import { total } from \"./total\";\nlet found: unknown = total({ a: 1 });\nexport { found };\n"
    );
    assert_eq!(
        read(&project, "src/total.ts"),
        "export function total(of: { a: number }): number {\n  let n = 0;\n  for (let key of Object.keys(of)) {\n    if (key !== \"b\") n += 1;\n  }\n  if (n === 0) throw new Error(\"empty\");\n  return n;\n}\n"
    );
    assert_eq!(read(&project, "src/unused.ts"), "var a = 1;\n", "no entry point reaches it");
    assert_eq!(project.rt("fix"), Ran::new(0, "", "there is nothing to rewrite\n"));
    assert_eq!(project.rt("fix src/unused.ts").err, "made 1 rewrite in 1 file\n");
    assert_eq!(project.rt("fix --quiet"), Ran::new(0, "", ""));
}

#[test]
fn a_rewrite_that_gives_a_new_error_is_not_made() {
    let text = "function size(n: any): number {\n  return n.size;\n}\nfunction same(a: any): boolean {\n  return a === 1;\n}\nvar b = size({ size: 1 });\nexport { b, same };\n";
    let project = Project::app(&[("src/main.ts", text)]);
    let ran = project.rt("fix");
    assert_eq!((ran.code, ran.out.as_str()), (1, ""));
    assert!(ran.err.starts_with("error[strict::any]"), "{}", ran.err);
    assert!(ran.err.ends_with("\n1 error\nmade 2 rewrites in 1 file\n"), "{}", ran.err);
    assert_eq!(read(&project, "src/main.ts"), text.replace("a: any", "a: unknown").replace("var", "let"));
}

#[test]
fn the_byte_order_mark_and_the_files_with_nothing_to_change_stay() {
    let project = Project::app(&[]);
    project.write("src/main.ts", b"\xef\xbb\xbfvar a = 1;\nexport { a };\n");
    assert_eq!(project.rt("fix").code, 0);
    assert_eq!(fs::read(project.0.join("src/main.ts")).expect("the file"), b"\xef\xbb\xbflet a = 1;\nexport { a };\n");
}

#[test]
fn a_dependency_is_not_changed() {
    let project = Project::new(&[
        ("app/src/main.ts", "import { one } from \"other\";\nvar two = one + 1;\nexport { two };\n"),
        ("other/src/mod.ts", "var one = 1;\nexport { one };\n"),
        ("other/rt.toml", &MANIFEST.replace("app", "other")),
    ]);
    project.write("app/rt.toml", format!("{MANIFEST}[dependencies]\nother = {{ path = \"../other\" }}\n").as_bytes());
    let ran = project.rt_in("app", "fix");
    assert!(ran.err.ends_with("made 1 rewrite in 1 file\n"), "{}", ran.err);
    assert_eq!(read(&project, "other/src/mod.ts"), "var one = 1;\nexport { one };\n");
    assert!(read(&project, "app/src/main.ts").contains("let two"));
}

#[test]
fn a_file_that_cannot_be_written_is_an_error_of_the_machine() {
    let project = Project::app(&[("src/main.ts", "var a = 1;\nexport { a };\n")]);
    let path = project.0.join("src/main.ts");
    let mut rights = fs::metadata(&path).expect("the file").permissions();
    rights.set_readonly(true);
    fs::set_permissions(&path, rights).expect("read only");
    let ran = project.rt("fix");
    // The superuser writes it all the same.
    if fs::OpenOptions::new().write(true).open(&path).is_ok() {
        assert_eq!(ran.code, 0);
    } else {
        assert!(ran.code == 3 && ran.err.starts_with("error: cannot write `src/main.ts`: "), "{ran:?}");
    }
}

#[test]
fn without_a_project_there_is_nothing_to_fix() {
    let ran = Project::new(&[("src/main.ts", "")]).rt("fix");
    assert!(ran.code == 78 && ran.err.starts_with("error: there is no `rt.toml`"), "{ran:?}");
}

#[test]
fn check_shows_the_rewrite() {
    let project = Project::app(&[("src/main.ts", "var a = 1;\nexport { a };\n")]);
    let ran = project.rt("check");
    assert!(ran.err.contains("not assigned again.\n  |   let a = 1;\n"), "{}", ran.err);
    assert!(project.rt("check --format json").out.contains("\"text\":\"let\""));
}
