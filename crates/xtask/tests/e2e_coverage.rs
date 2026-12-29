//! 065 FR-005: each system test names what it covers, and the criteria without one are listed.

use std::fs;
use std::path::{Path, PathBuf};

use xtask::e2e_coverage::{check, read_all};

const CONTRACT: &str = "specs/065-e2e-and-examples/contracts/system-criteria.md";

struct Repository(PathBuf);

impl Repository {
    fn new(tag: &str, tests: &str) -> Self {
        let root = Self(std::env::temp_dir().join(format!("rt-e2e-coverage-{tag}-{}", std::process::id())));
        root.write("specs/014-server/spec.md", "- **FR-001**: a.\n- **SC-001**: b.\n- **SC-002**: c.\n");
        root.write("specs/notes/spec.md", "- **SC-009**: a folder that is not a specification.\n");
        let rows = "| Criterion | Suite |\n| --- | --- |\n| 014/SC-001 | examples |\n| 014/SC-002 | cli |\n";
        root.write(CONTRACT, rows);
        root.write("e2e/tests/routes.rs", tests);
        root.write("e2e/notes.txt", "// covers 099/SC-001\n#[test]\nfn is_no_test() {}\n");
        root
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.0.join(path);
        fs::create_dir_all(full.parent().expect("a folder")).expect("the folder");
        fs::write(full, text).expect("the file");
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_criterion_is_covered_by_the_test_that_names_it() {
    let tests = "// covers 014/SC-001, 014/FR-001\n#[test]\nfn answers() {}\n";
    let root = Repository::new("named", tests);
    let coverage = read_all(&root.0).expect("it is read");
    assert_eq!(coverage.covered.into_iter().collect::<Vec<_>>(), ["014/SC-001"]);
    assert_eq!(coverage.missing.into_iter().collect::<Vec<_>>(), ["014/SC-002"]);
    assert_eq!(coverage.wrong, Vec::<String>::new());
    assert_eq!(check(&root.0), Ok(vec!["`014/SC-002` has no system test".to_owned()]));
}

#[test]
fn a_test_without_its_comment_and_an_unknown_name_are_wrong() {
    let tests = "fn helper() {}\n\n#[test]\nfn first() {}\n\n// covers 014/SC-001\n// covers 014/SC-002, 014/SC-003\n\
                 #[test]\nfn second() {}\n\n#[test]\nfn third() {}\n";
    let root = Repository::new("wrong", tests);
    root.write(CONTRACT, "| 014/SC-001 | cli |\n| 015/SC-001 | cli |\n");
    let expected = [
        "e2e/tests/routes.rs: `first` does not say what it covers",
        "e2e/tests/routes.rs: `third` does not say what it covers",
        "e2e: no specification has `014/SC-003`",
        &format!("{CONTRACT}: no specification has `015/SC-001`"),
    ];
    assert_eq!(read_all(&root.0).expect("it is read").wrong, expected);
}

#[test]
fn what_cannot_be_read_is_an_error() {
    let root = Repository::new("unread", "");
    fs::remove_dir_all(root.0.join("e2e")).expect("it is removed");
    assert!(check(&root.0).is_err_and(|error| error.contains("e2e")));
    fs::remove_file(root.0.join(CONTRACT)).expect("it is removed");
    assert!(check(&root.0).is_err_and(|error| error.starts_with(CONTRACT)));
}

#[test]
fn the_tests_of_this_repository_name_what_they_cover() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert_eq!(read_all(&root).expect("it is read").wrong, Vec::<String>::new());
}
