//! `rt migrate` on the sample application of `rt-migrate` (070 FR-002, SC-002).

use std::fs;
use std::path::Path;

use crate::support::Project;
use crate::{installed, read};

/// The sample application, in the folder `shop` of a new project.
fn sample() -> Project {
    let project = installed(&[("shop/public/logo.svg", "<svg/>\n"), ("shop/dist/server.ts", "export {};\n")]);
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rt-migrate/tests/express/shop");
    copy(&from, &project.0.join("shop"));
    project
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
    let left = "{\"code\":\"habit::express-handler\",";
    assert!(checked.out.lines().all(|line| line.starts_with(left) && line.contains("src/handlers/orders.ts")));
    assert_eq!(checked.out.lines().count(), 1, "{}", checked.out);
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
    assert_eq!(usage("migrate shop"), "error: `--from` says the framework: express");
    assert_eq!(usage("migrate shop --from koa"), "error: `--from` is one of express, not `koa`");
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
