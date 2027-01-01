//! The orders of the dependencies over projects on disk, with a registry of this machine.

use crate::support::{Project, Ran};
use crate::toolchain::install;
use rt_pkg_test::{Folder, Registry, VERIFIED, manifest};

/// A project that asks this registry, with a main module.
fn shop(registry: &Registry, needs: &str, main: &str) -> Project {
    let text = manifest("shop", "1.0.0", needs) + &registry.table();
    Project::new(&[("app/rt.toml", &text), ("app/src/main.ts", main)])
}

fn rt(project: &Project, line: &str) -> Ran {
    project.rt_in("app", line)
}

fn read(project: &Project, path: &str) -> String {
    std::fs::read_to_string(project.0.join(path)).expect(path)
}

/// The first line of what went wrong, with its code.
fn wrong(ran: &Ran) -> (i32, &str) {
    (ran.code, ran.err.lines().next().unwrap_or_default())
}

const USES_DATES: &str = "import { version } from \"dates\";\nconsole.log(version);\n";

#[test]
fn a_package_is_added_checked_and_removed() {
    let registry = Registry::new();
    registry.publish("dates", "2.0.0", "");
    registry.publish("dates", "2.1.0", "zones = \"^1\"");
    registry.publish("dates", "3.0.0-beta.1", "");
    registry.publish("zones", "1.2.0", "");
    let project = shop(&registry, "", USES_DATES);
    let ran = rt(&project, "check");
    assert_eq!(wrong(&ran), (1, "error[module::not-declared]: `dates` is not a dependency of rt.toml"));

    let said = "[dependencies] dates = \"^2.1.0\"\nadded dates 2.1.0\nadded zones 1.2.0\n";
    assert_eq!(rt(&project, "add dates"), Ran::new(0, "", said));
    assert!(read(&project, "app/rt.toml").contains("[dependencies]\ndates = \"^2.1.0\"\n"));
    assert_eq!(rt(&project, "check"), Ran::new(0, "", "checked 2 modules: no errors\n"));
    assert_eq!(rt(&project, "check --frozen").code, 0, "everything is on the machine");

    assert_eq!(rt(&project, "remove dates --quiet"), Ran::new(0, "", ""));
    assert!(!read(&project, "app/rt.toml").contains("dates"));
    assert!(!read(&project, "app/rt.lock").contains("zones"));
    let ran = rt(&project, "remove dates");
    assert_eq!(wrong(&ran), (2, "error: `rt.toml` has no dependency `dates`"));
}

#[test]
fn a_package_of_another_is_not_of_the_project() {
    let registry = Registry::new();
    registry.publish("dates", "2.1.0", "zones = \"^1\"");
    registry.publish("zones", "1.2.0", "");
    let project = shop(&registry, "dates = \"2\"", "import { version } from \"zones\";\nconsole.log(version);\n");
    let ran = rt(&project, "check");
    assert_eq!(wrong(&ran), (1, "error[module::not-declared]: `zones` is not a dependency of rt.toml"));
}

#[test]
fn a_package_comes_from_a_folder_or_from_the_tests() {
    let registry = Registry::new();
    registry.publish("mocks", "0.3.0", "");
    let project = shop(&registry, "", "import { n } from \"own\";\nconsole.log(n);\n");
    project.write("own/rt.toml", manifest("own", "0.1.0", "").as_bytes());
    project.write("own/src/mod.ts", b"export const n = 1;\n");
    let ran = rt(&project, "add --path ../own");
    assert_eq!(ran, Ran::new(0, "", "[dependencies] own = { path = \"../own\" }\nadded own 0.1.0\n"));
    assert_eq!(rt(&project, "check").code, 0);
    let ran = rt(&project, "add mocks@0.3 --dev");
    assert_eq!(ran, Ran::new(0, "", "[dev-dependencies] mocks = \"0.3\"\nadded mocks 0.3.0\n"));
    assert_eq!(rt(&project, "add mocks").code, 0, "it moves to the other table");
    let text = read(&project, "app/rt.toml");
    assert!(text.contains("mocks = \"^0.3.0\"") && !text.contains("\"0.3\""), "{text}");
}

#[test]
fn a_package_that_cannot_be_added_leaves_the_manifest() {
    let registry = Registry::new();
    registry.publish("a", "1.0.0", "x = \"^1\"");
    registry.publish("b", "1.0.0", "x = \"^2\"");
    registry.publish("x", "1.5.0", "");
    registry.publish("x", "2.5.0", "");
    let project = shop(&registry, "a = \"1\"", "export {};\n");
    assert_eq!(rt(&project, "check").code, 0);
    let before = read(&project, "app/rt.toml");
    let ran = rt(&project, "add b");
    assert_eq!(wrong(&ran), (1, "error[dep::conflict]: no version of `x` fits every requirement"));
    assert!(ran.err.contains("a → x ^1") && ran.err.contains("b → x ^2"), "{}", ran.err);
    let ran = rt(&project, "add express");
    assert_eq!(ran.code, 1);
    assert!(ran.err.starts_with("error[dep::npm]: ") && ran.err.contains("rt:http"), "{}", ran.err);
    let ran = rt(&project, "add nobody-has-this");
    assert!(ran.err.starts_with("error[dep::not-found]: ") && ran.code == 1, "{}", ran.err);
    registry.publish("y", "1.0.0", "");
    let ran = rt(&project, "add y --locked");
    assert!(ran.code == 1 && ran.err.starts_with("error[dep::locked]: "), "{}", ran.err);
    assert_eq!(read(&project, "app/rt.toml"), before);
}

#[test]
fn the_arguments_of_add_are_checked_before_anything_changes() {
    let registry = Registry::new();
    let project = shop(&registry, "", "export {};\n");
    let usage = |line: &str| {
        let ran = rt(&project, line);
        assert_eq!(ran.code, 2, "{line}: {}", ran.err);
        ran.err.lines().next().expect("a line").to_owned()
    };
    assert_eq!(usage("add"), "error: `rt add` needs the name of a package");
    assert!(usage("add Dates").starts_with("error: `Dates` cannot name a package; "));
    assert_eq!(usage("add a@latest"), "error: `latest` is no requirement; one is like `^2.1` or `1.4.0`");
    assert_eq!(usage("add a --tag v1"), "error: `--tag`, `--rev` and `--branch` go with `--git`");
    assert_eq!(usage("add a --registry ours"), "error: `[registries]` has no `ours`");
    assert!(usage("add a --path . --git x").starts_with("error: a package comes from one place"));
    assert!(usage("add a b --path .").contains("have one package"));
    assert!(usage("add a --crate").contains("needs the version of `a`"));
    assert_eq!(usage("update a"), "error: `rt.lock` has no package `a`");
    assert_eq!(usage("vendor ../out"), "error: `../out` is not a folder inside the project");
    assert_eq!(registry.asked(), Vec::<String>::new());
}

#[test]
fn versions_move_only_when_they_are_asked_to() {
    let registry = Registry::new();
    registry.publish("dates", "2.0.0", "");
    let project = shop(&registry, "dates = \"2\"", USES_DATES);
    assert_eq!(rt(&project, "check").code, 0);
    assert_eq!(rt(&project, "outdated"), Ran::new(0, "", "every package is at its latest version\n"));
    registry.publish("dates", "2.1.0", "");
    registry.publish("dates", "2.2.0", "");
    registry.publish("dates", "3.0.0", "");
    let table = "package  locked  compatible  latest\ndates    2.0.0   2.2.0       3.0.0\n";
    assert_eq!(rt(&project, "outdated"), Ran::new(0, table, ""));
    let json = "[{\"name\":\"dates\",\"locked\":\"2.0.0\",\"compatible\":\"2.2.0\",\"latest\":\"3.0.0\"}]\n";
    assert_eq!(rt(&project, "outdated --json"), Ran::new(0, json, ""));
    assert!(read(&project, "app/rt.lock").contains("2.0.0"));
    let precise = "update dates --precise 2.1.0";
    assert_eq!(rt(&project, precise), Ran::new(0, "", "updated dates 2.0.0 → 2.1.0\n"));
    assert_eq!(rt(&project, "update"), Ran::new(0, "", "updated dates 2.1.0 → 2.2.0\n"));
    assert_eq!(rt(&project, "update dates"), Ran::new(0, "", "every package is at the highest version that fits\n"));
}

#[test]
fn the_tree_has_each_package_with_its_origin() {
    let registry = Registry::new();
    registry.publish("a", "1.0.0", "x = \"1\"");
    registry.publish("b", "1.0.0", "a = \"1\"\nx = \"1\"");
    registry.publish("x", "1.0.0", "y = \"1\"");
    registry.publish("y", "1.0.0", "");
    let project = shop(&registry, "a = \"1\"\nb = \"1\"", "export {};\n");
    let from = format!("(registry {})", registry.address);
    let tree = format!(
        "shop 1.0.0\n├── a 1.0.0 {from}\n│   └── x 1.0.0 {from}\n│       └── y 1.0.0 {from}\n└── b 1.0.0 {from}\n    \
         ├── a 1.0.0 {from} (*)\n    └── x 1.0.0 {from} (*)\n"
    );
    assert_eq!(rt(&project, "tree"), Ran::new(0, &tree, ""));
    let short = format!("shop 1.0.0\n├── a 1.0.0 {from}\n└── b 1.0.0 {from}\n");
    assert_eq!(rt(&project, "tree --depth 1"), Ran::new(0, &short, ""));
    let two = format!(
        "shop 1.0.0\n├── a 1.0.0 {from}\n│   └── x 1.0.0 {from}\n└── b 1.0.0 {from}\n    ├── a 1.0.0 {from} (*)\n    \
         └── x 1.0.0 {from}\n"
    );
    assert_eq!(rt(&project, "tree --depth 2"), Ran::new(0, &two, ""));
    let users = format!("a 1.0.0 {from}\n├── b 1.0.0 {from}\n│   └── shop 1.0.0\n└── shop 1.0.0\n");
    assert_eq!(rt(&project, "tree --invert a"), Ran::new(0, &users, ""));
    assert_eq!(rt(&project, "tree --invert z"), Ran::new(2, "", "error: nothing needs a package `z`\n"));
    assert_eq!(rt(&project, "tree --layers").code, 2);
}

#[test]
fn an_advisory_of_a_locked_version_fails_from_a_severity_up() {
    let registry = Registry::new();
    registry.publish("dates", "2.0.0", "");
    let project = shop(&registry, "dates = \"2\"", USES_DATES);
    assert_eq!(rt(&project, "audit"), Ran::new(0, "", "0 advisories in rt and 1 package\n"));
    registry.warn(
        "{\"id\":\"RT-1\",\"package\":\"dates\",\"affected\":\">=2.0.0 <2.0.3\",\"fixed\":\"2.0.3\",\"severity\":\"medium\",\
         \"description\":\"It reads a date twice.\"},{\"id\":\"RT-2\",\"package\":\"dates\",\"affected\":\"<1\",\
         \"severity\":\"critical\",\"description\":\"Another.\"}",
    );
    let told = "RT-1 medium: `dates` 2.0.0: It reads a date twice.\n  affects >=2.0.0 <2.0.3; corrected in 2.0.3\n";
    assert_eq!(rt(&project, "audit"), Ran::new(0, told, "1 advisory in rt and 1 package\n"));
    assert_eq!(rt(&project, "audit --deny medium --quiet"), Ran::new(1, told, ""));
    let ran = rt(&project, "audit --json --offline");
    let start = "[{\"id\":\"RT-1\",\"package\":\"dates\",\"version\":\"2.0.0\",\"severity\":\"medium\"";
    assert!(ran.code == 0 && ran.out.starts_with(start), "the downloaded feed is used: {ran:?}");
}

#[test]
fn an_advisory_of_rt_fails_in_a_project_without_packages() {
    let registry = Registry::new();
    let project = shop(&registry, "", "console.log(1);\n");
    let warn = |affected: &str| {
        let (start, end) =
            ("{\"id\":\"RT-1\",\"package\":\"rt\"", "\"severity\":\"high\",\"description\":\"A leak.\"}");
        registry.warn(&format!("{start},\"affected\":\"{affected}\",{end}"));
    };
    warn("<0.0.1");
    assert_eq!(rt(&project, "audit"), Ran::new(0, "", "0 advisories in rt and 0 packages\n"));
    let version = env!("CARGO_PKG_VERSION");
    warn(&format!("<={version}"));
    let told = format!("RT-1 high: `rt` {version}: A leak.\n  affects <={version}; no version corrects it\n");
    assert_eq!(rt(&project, "audit"), Ran::new(1, &told, "1 advisory in rt and 0 packages\n"));
}

#[test]
fn the_audit_tells_where_the_packages_were_built() {
    let registry = Registry::new();
    registry.publish("dates", "2.0.0", "");
    registry.publish_with("words", "1.0.0", "", VERIFIED);
    let project = shop(&registry, "dates = \"2\"\nwords = \"1\"", USES_DATES);
    assert_eq!(
        rt(&project, "audit --provenance"),
        Ran::new(0, "unverified  dates 2.0.0\nverified    words 1.0.0\n", "")
    );
    let ran = rt(&project, "audit --provenance --json");
    let start = "[{\"name\":\"dates\",\"version\":\"2.0.0\",\"provenance\":\"unverified\",\"signer\":\"ed25519:";
    assert!(ran.code == 0 && ran.out.starts_with(start), "{ran:?}");
    // What somebody writes in the lock is not what the registry signed.
    let lock = read(&project, "app/rt.lock").replacen("\nsigner", "\nprovenance = \"verified\"\nsigner", 1);
    project.write("app/rt.lock", lock.as_bytes());
    let ran = rt(&project, "audit --provenance");
    assert!(ran.code == 1 && ran.err.starts_with("error[dep::signature]: "), "{ran:?}");
}

#[test]
fn the_packages_of_the_repository_need_no_network_and_no_cache() {
    let registry = Registry::new();
    registry.publish("dates", "2.0.0", "");
    let project = shop(&registry, "dates = \"2\"", USES_DATES);
    assert_eq!(rt(&project, "vendor"), Ran::new(0, "", "copied 1 package to `vendor`\n"));
    assert!(read(&project, "app/rt.toml").contains("[dependencies.policy]\nvendor = \"vendor\"\n"));
    std::fs::remove_dir_all(project.0.join("user-cache")).expect("the cache");
    registry.asked();
    assert_eq!(rt(&project, "check --frozen"), Ran::new(0, "", "checked 2 modules: no errors\n"));
    assert_eq!(registry.asked(), Vec::<String>::new());
    project.write("app/vendor/dates/src/mod.ts", b"export const version = \"other\";\n");
    let ran = rt(&project, "check");
    assert!(ran.code == 1 && ran.err.starts_with("error[dep::checksum]: "), "{}", ran.err);
}

#[test]
fn a_registry_that_does_not_answer_is_of_the_machine() {
    let text = manifest("shop", "1.0.0", "dates = \"2\"") + "\n[registries]\ndefault = \"http://127.0.0.1:1\"\n";
    let project = Project::new(&[("app/rt.toml", &text), ("app/src/main.ts", USES_DATES)]);
    for line in ["check", "check --offline", "tree", "build"] {
        let ran = rt(&project, line);
        assert!(ran.code == 3 && ran.err.starts_with("error[dep::source]: "), "{line}: {ran:?}");
    }
    let ran = rt(&project, "check --format json");
    assert!(ran.code == 3 && ran.out.contains("dep::source"), "{ran:?}");
}

#[test]
fn the_bill_of_an_executable_has_the_packages_it_reaches() {
    let registry = Registry::new();
    registry.publish("dates", "2.1.0", "zones = \"^1\"");
    registry.publish("zones", "1.2.0", "");
    registry.publish("mocks", "0.3.0", "");
    let needs = "dates = \"2\"\n[dev-dependencies]\nmocks = \"0.3\"";
    let project = shop(&registry, needs, USES_DATES);
    install(&project);
    let ran = rt(&project, "build --target linux-arm64");
    assert_eq!(ran.code, 0, "{}", ran.err);
    let bill = read(&project, "app/dist/shop.cdx.json");
    for has in
        ["\"name\":\"dates\",\"version\":\"2.1.0\",\"hashes\"", "\"name\":\"zones\",\"version\":\"1.2.0\",\"hashes\""]
    {
        assert!(bill.contains(has), "{has}: {bill}");
    }
    assert!(!bill.contains("mocks"), "{bill}");
}

#[test]
fn what_was_retracted_does_not_hide_the_versions_of_the_others() {
    let registry = Registry::new();
    registry.publish("dates", "2.0.0", "");
    registry.publish("words", "1.0.0", "");
    let project = shop(&registry, "dates = \"2\"\nwords = \"1\"", "export {};\n");
    assert_eq!(rt(&project, "check").code, 0);
    registry.tamper("words", "1.0.0", "\"checksum\"", "\"yanked\":true,\"checksum\"");
    registry.publish("dates", "2.1.0", "");
    let table = "package  locked  compatible  latest\ndates    2.0.0   2.1.0       2.1.0\n";
    assert_eq!(rt(&project, "outdated"), Ran::new(0, table, ""));
}

#[test]
fn an_older_version_is_not_a_newer_one() {
    let registry = Registry::new();
    registry.publish("dates", "1.9.0", "");
    registry.publish("dates", "2.0.0-beta.1", "");
    let project = shop(&registry, "dates = \"^2.0.0-beta.1\"", "export {};\n");
    assert_eq!(rt(&project, "outdated"), Ran::new(0, "", "every package is at its latest version\n"));
    registry.publish("dates", "2.0.0-beta.2", "");
    let table = "package  locked        compatible    latest\ndates    2.0.0-beta.1  2.0.0-beta.2  2.0.0-beta.2\n";
    assert_eq!(rt(&project, "outdated"), Ran::new(0, table, ""));
}

#[test]
fn the_filters_of_the_person_do_not_change_a_git_package() {
    let folder = Folder::new(&[("pay/rt.toml", &manifest("pay", "1.0.0", ""))]);
    folder.write("pay/.gitattributes", "*.ts filter=loud\n");
    folder.write("pay/src/mod.ts", "export const n = 1;\n");
    folder.commit("pay");
    folder.write("config", "[filter \"loud\"]\n\tsmudge = sed s/1/2/\n");
    let needs = format!("pay = {{ git = \"file://{}\" }}", folder.0.join("pay").display());
    let project =
        Project::new(&[("app/rt.toml", &manifest("shop", "1.0.0", &needs)), ("app/src/main.ts", "export {};\n")]);
    assert_eq!(rt(&project, "check").code, 0);
    std::fs::remove_dir_all(project.0.join("user-cache")).expect("the cache");
    let mut command = project.command("app", "check --locked");
    let ran = Ran::of(&command.env("GIT_CONFIG_GLOBAL", folder.0.join("config")).output().expect("rt runs"));
    assert_eq!(ran.code, 0, "{}", ran.err);
}

#[test]
fn a_crate_may_have_a_low_line_in_its_name() {
    let text = manifest("shop", "1.0.0", "once_cell = { crate = \"1\" }");
    let project = Project::new(&[("app/rt.toml", &text), ("app/src/main.ts", "export {};\n")]);
    assert_eq!(rt(&project, "remove once_cell --quiet --offline"), Ran::new(0, "", ""));
    let ran = rt(&project, "add once_cell@1");
    assert_eq!(wrong(&ran).0, 2);
    assert!(ran.err.starts_with("error: `once_cell` cannot name a package; "), "{}", ran.err);
    let ran = rt(&project, "add --crate once_cell@1 --offline");
    assert!(ran.code != 2 && !ran.err.contains("cannot name"), "{}", ran.err);
    let ran = rt(&project, "add --crate Once@1");
    assert_eq!(wrong(&ran).0, 2);
}
