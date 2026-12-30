//! A build after another one (018 FR-010): when nothing it reads or writes has changed, it does nothing.

mod support;
mod toolchain;

use support::{MANIFEST, Project, Ran};
use toolchain::install;

const BUILD: &str = "build --target linux-arm64";
const UP_TO_DATE: &str = "`dist/app` is up to date: ";

/// A project that is built, with an import of a name that has no file with an extension.
fn built() -> Project {
    let project = Project::app(&[
        ("src/main.ts", "import { one } from \"./one\";\nexport default { fetch(): number { return one(); } };\n"),
        ("src/one.ts", "export function one(): number {\n  return 1;\n}\n"),
    ]);
    install(&project);
    said(&project, BUILD, "built `dist/app` for linux-arm64: ");
    project
}

fn said(project: &Project, line: &str, expected: &str) {
    let ran = project.rt(line);
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.err.contains(expected), "{line}: {}", ran.err);
}

#[test]
fn a_build_without_changes_does_nothing() {
    let project = built();
    let path = project.0.join("dist/app");
    let before = std::fs::metadata(&path).and_then(|about| about.modified()).expect("the executable");
    said(&project, BUILD, UP_TO_DATE);
    let after = std::fs::metadata(&path).and_then(|about| about.modified()).expect("the executable");
    assert_eq!(before, after);
    assert_eq!(project.rt(&format!("{BUILD} --quiet")), Ran::new(0, "", ""));
    project.write("notes.txt", b"nothing imports it");
    said(&project, BUILD, "built `dist/app`");
    said(&project, BUILD, UP_TO_DATE);
}

#[test]
fn a_change_of_what_it_read_builds_again() {
    let newer = MANIFEST.replace("1.0.0", "1.0.1");
    let changes: [(&str, &[u8]); 5] = [
        ("src/one.ts", b"export function one(): number {\n  return 2;\n}\n"),
        ("rt.toml", newer.as_bytes()),
        ("rt.lock", b"version = 1\n"),
        ("toolchain/lib/rt/linux-arm64-musl/librt_runtime.a", b"!<arch>\n"),
        ("dist/app", b"another file"),
    ];
    for (path, bytes) in changes {
        let project = built();
        project.write(path, bytes);
        said(&project, BUILD, "built `dist/app`");
        said(&project, BUILD, UP_TO_DATE);
    }
}

#[test]
fn the_same_code_is_not_linked_again() {
    let project = built();
    let changed = || std::fs::metadata(project.0.join("dist/app")).and_then(|about| about.modified()).expect("a time");
    let before = changed();
    project.write("src/one.ts", b"export function one(): number {\n  return 1; // the first number\n}\n");
    said(&project, BUILD, "built `dist/app`");
    assert_eq!(changed(), before);
    project.write("src/one.ts", b"export function one(): number {\n  return 2;\n}\n");
    said(&project, BUILD, "built `dist/app`");
    assert_ne!(changed(), before);
}

#[test]
fn a_file_where_an_import_looked_first_builds_again() {
    let project = built();
    project.write("src/one.tsx", b"export function one(): number {\n  return 3;\n}\n");
    assert!(!project.rt(BUILD).err.contains(UP_TO_DATE));
}

#[test]
fn an_executable_that_is_gone_is_made_again() {
    let project = built();
    std::fs::remove_file(project.0.join("dist/app")).expect("removed");
    said(&project, BUILD, "built `dist/app`");
}

#[test]
fn other_options_are_another_build() {
    let project = built();
    said(&project, &format!("{BUILD} --strip"), "built `dist/app`");
    said(&project, &format!("{BUILD} --strip"), UP_TO_DATE);
    said(&project, BUILD, "built `dist/app`");
    assert!(project.rt(&format!("{BUILD} --emit ir")).out.contains(".rt/ir/"));
}

#[test]
fn a_build_that_warns_warns_again() {
    let project = built();
    project.write("tsconfig.json", b"{}");
    for _ in 0..2 {
        said(&project, BUILD, "project::tsconfig-drift");
    }
}

#[test]
fn a_record_that_is_not_whole_is_not_used() {
    let project = built();
    let folder = project.0.join(".rt/cache/v1/build");
    for entry in std::fs::read_dir(folder).expect("the records") {
        std::fs::write(entry.expect("an entry").path(), "").expect("damaged");
    }
    said(&project, BUILD, "built `dist/app`");
    said(&project, BUILD, UP_TO_DATE);
}
