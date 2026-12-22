//! `cargo xtask check-rtx` over small repositories (040 FR-013 to FR-015).

use std::path::PathBuf;

use xtask::check_rtx::check;

/// A repository with a page for `rtx:thing` and more files; removed at the end of the test.
struct Repository(PathBuf);

impl Repository {
    fn new(name: &str, status: &str, files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!("rt-check-rtx-{}-{name}", std::process::id()));
        let repository = Self(root);
        let page = format!(
            "+++\nsummary = \"Things.\"\nspecification = \"040\"\nentered = \"2026-12-22\"\nsince = \"1.1\"\nstatus = \"{status}\"\n+++\n\n## Stabilization criteria\n\n- One.\n"
        );
        repository.write("std/rtx/thing/README.md", &page);
        repository.write("std/rtx/thing/mod.ts", "");
        repository.write("specs/040-cli/spec.md", "");
        for (path, text) in files {
            repository.write(path, text);
        }
        repository
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        std::fs::write(path, text).expect("the file");
    }

    fn found(&self, next: &str) -> Vec<String> {
        check(&self.0, next).expect("a version")
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const LEAVES: &str =
    "# rt 1.3\n\n## Experimental modules that leave\n\n- `rtx:thing` in 1.4: nobody used it.\n\n## Fixes\n";

#[test]
fn a_repository_without_experimental_modules_is_right() {
    assert_eq!(check(&PathBuf::from("/none"), "1.0.0"), Ok(Vec::new()));
    assert!(check(&PathBuf::from("/none"), "one").is_err());
}

#[test]
fn this_repository_is_right() {
    assert_eq!(check(&xtask::repository_root(), env!("CARGO_PKG_VERSION")), Ok(Vec::new()));
}

#[test]
fn a_page_is_whole_and_its_specification_exists() {
    let repository = Repository::new("page", "experimental", &[("std/rtx/other/README.md", "# Other\n")]);
    let expected = ["std/rtx/other has no mod.ts", "std/rtx/other/README.md does not start with `+++`"];
    assert_eq!(repository.found("1.1.0"), expected);
    std::fs::remove_dir_all(repository.0.join("std/rtx/other")).expect("removed");
    std::fs::remove_dir_all(repository.0.join("specs/040-cli")).expect("removed");
    let expected = ["std/rtx/thing/README.md names the specification 040, which does not exist"];
    assert_eq!(repository.found("1.1.0"), expected);
}

#[test]
fn two_minor_releases_are_the_term() {
    let repository = Repository::new("term", "experimental", &[]);
    assert_eq!(repository.found("1.3.0"), Vec::<String>::new());
    let late =
        "std/rtx/thing/README.md is experimental since 1.1: after 2 minor releases a module becomes stable or leaves";
    assert_eq!(repository.found("1.4.0"), [late]);
    assert_eq!(repository.found("2.0.0"), [late]);
    assert_eq!(Repository::new("stabilizing", "stabilizing", &[]).found("1.4.0"), Vec::<String>::new());
}

#[test]
fn a_stable_module_has_its_new_name_and_its_decision() {
    let repository = Repository::new("stable", "stable in 1.2", &[]);
    let expected = [
        "std/rtx/thing/README.md says that it is stable, and there is no std/thing/mod.ts",
        "docs/decisions.md has no decision \"Stabilization of `rtx:thing`\"",
    ];
    assert_eq!(repository.found("1.2.0"), expected);
    repository.write("std/thing/mod.ts", "");
    repository.write("docs/decisions.md", "## D-100. Stabilization of `rtx:thing`\n");
    assert_eq!(repository.found("1.2.0"), Vec::<String>::new());
}

#[test]
fn a_removal_is_announced_one_minor_release_before() {
    let repository = Repository::new("removal", "removed in 1.4", &[]);
    assert_eq!(repository.found("1.2.0"), Vec::<String>::new());
    assert_eq!(repository.found("1.3.0"), ["docs/releases/1.3.md does not announce that `rtx:thing` leaves"]);
    repository.write("docs/releases/1.3.md", LEAVES);
    assert_eq!(repository.found("1.3.0"), Vec::<String>::new());
    let late = "std/rtx/thing/README.md says that it left in 1.4, and the next release is 1.4";
    assert_eq!(repository.found("1.4.0"), [late]);
    std::fs::remove_dir_all(repository.0.join("std/rtx")).expect("removed");
    let removed = "## Experimental modules removed\n\n- `rtx:thing`\n";
    repository.write("docs/releases/1.4.md", removed);
    assert_eq!(repository.found("1.4.0"), Vec::<String>::new());
    repository.write("docs/releases/1.4.md", &format!("{removed}- `rtx:other`\n"));
    let surprise = "docs/releases/1.4.md removes `rtx:other`, and the release before does not announce it";
    assert_eq!(repository.found("1.5.0"), [surprise]);
}
