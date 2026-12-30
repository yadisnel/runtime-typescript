//! `rt migrate` on the sample application of `rt-migrate` (070 FR-002, SC-002).

use std::fs;
use std::path::{Path, PathBuf};

use crate::support::Project;
use crate::{installed, read};

/// The sample application of Express, in the folder `shop` of a new project.
fn sample() -> Project {
    let project = installed(&[("shop/public/logo.svg", "<svg/>\n"), ("shop/dist/server.ts", "export {};\n")]);
    copy(&samples().join("express/shop"), &project.0.join("shop"));
    project
}

/// The folder of the sample applications.
fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../rt-migrate/tests")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a folder");
    for entry in fs::read_dir(from).expect("a folder").flatten() {
        let (path, place) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy(&path, &place);
        } else {
            fs::copy(path, place).expect("a copy");
        }
    }
}

#[test]
fn what_does_not_compile_has_a_habit() {
    let project = sample();
    let ran = project.rt("migrate shop --from express");
    assert_eq!((ran.code, ran.out.as_str()), (0, ""), "{}", ran.err);
    assert!(ran.err.starts_with("converted "), "{}", ran.err);
    assert!(read(&project, "shop-rt/rt.toml").ends_with("\n[server]\nport = 4000\n"));
    assert_eq!(read(&project, "shop-rt/public/logo.svg"), "<svg/>\n");
    assert!(!project.0.join("shop-rt/src/dist").exists());
    assert_eq!(project.rt_in("shop-rt", "fmt --check").code, 0);

    let checked = project.rt_in("shop-rt", "check --format json");
    assert_eq!(checked.code, 1, "{}", checked.err);
    let codes = ["habit::express-app", "habit::express-handler"].map(|code| format!("{{\"code\":\"{code}\","));
    let lines: Vec<&str> = checked.out.lines().collect();
    assert_eq!(lines.len(), codes.len(), "{}", checked.out);
    for (line, code) in lines.iter().zip(&codes) {
        assert!(line.starts_with(code) && line.contains("src/handlers/orders.ts"), "{line}");
    }
}

#[test]
fn a_project_of_next_has_its_routes_and_its_styles() {
    let project = installed(&[("notes/app/globals.css", "body { margin: 0 }\n"), ("notes/.next/a.ts", "export {};\n")]);
    copy(&samples().join("next/notes"), &project.0.join("notes"));
    let ran = project.rt("migrate notes --from next");
    assert_eq!((ran.code, ran.out.as_str()), (0, ""), "{}", ran.err);
    assert!(ran.err.starts_with("converted "), "{}", ran.err);
    let styles: Vec<PathBuf> = files_in(&project.0.join("notes-rt"));
    assert_eq!(styles.iter().filter(|path| path.ends_with("globals.css")).count(), 1, "{styles:?}");
    assert!(!styles.iter().any(|path| path.to_string_lossy().contains(".next")), "{styles:?}");
    let ran = project.rt_in("notes-rt", "fmt --check");
    assert_eq!(ran.code, 0, "{}{}", ran.out, ran.err);
}

#[test]
fn a_project_with_the_pages_router_has_its_layouts_and_its_endpoints() {
    let project = installed(&[]);
    copy(&samples().join("next/journal"), &project.0.join("journal"));
    let ran = project.rt("migrate journal --from next");
    assert_eq!((ran.code, ran.out.as_str()), (0, ""), "{}", ran.err);
    let ran = project.rt_in("journal-rt", "fmt --check");
    assert_eq!(ran.code, 0, "{}{}", ran.out, ran.err);
}

#[test]
fn a_project_of_remix_has_its_layouts_and_its_styles() {
    let project = installed(&[("library/app/styles/app.css", "body { margin: 0 }\n")]);
    copy(&samples().join("remix/library"), &project.0.join("library"));
    let ran = project.rt("migrate library --from remix");
    assert_eq!((ran.code, ran.out.as_str()), (0, ""), "{}", ran.err);
    let layout = read(&project, "library-rt/src/routes/_layout.tsx");
    assert!(layout.contains("import \"../app/styles/app.css\";\n"), "{layout}");
    assert_eq!(read(&project, "library-rt/src/app/styles/app.css"), "body { margin: 0 }\n");
    let ran = project.rt_in("library-rt", "fmt --check");
    assert_eq!(ran.code, 0, "{}{}", ran.out, ran.err);
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let paths = fs::read_dir(folder).expect("a folder").flatten().map(|entry| entry.path());
    paths.flat_map(|path| if path.is_dir() { files_in(&path) } else { vec![path] }).collect()
}

#[test]
fn a_wrong_command_says_why() {
    let project = sample();
    let usage = |line: &str| {
        let ran = project.rt(line);
        assert_eq!((ran.code, ran.out.as_str()), (2, ""), "{}", ran.err);
        ran.err.lines().next().expect("a message").to_owned()
    };
    assert_eq!(usage("migrate"), "error: `rt migrate` needs the folder of a project");
    assert_eq!(usage("migrate other --from express"), "error: `other` is not a folder");
    assert_eq!(usage("migrate shop"), "error: `--from` says the framework: express, next, remix");
    assert_eq!(usage("migrate shop --from koa"), "error: `--from` is one of express, next, remix, not `koa`");
    assert_eq!(usage("migrate shop --from express --out shop"), "error: the folder `shop` is not empty");
}

#[test]
fn the_report_goes_where_the_command_says() {
    let project = sample();
    let ran = project.rt("migrate shop --from express --out new/shop --report left.md --quiet");
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
    assert!(read(&project, "left.md").starts_with("# Migration report\n"));
    assert!(project.0.join("new/shop/src/routes/health/index.ts").is_file());
    assert!(!project.0.join("new/shop/migrate-report.md").exists());
}
