//! FR-021 with the real scripts: a specification with a requirement that no task covers fails the `specs` gate, and
//! this repository passes it.

use std::fs;

use xtask::gates::{self, System};

#[test]
fn an_orphan_requirement_fails_and_this_repository_passes() {
    let repo = xtask::repository_root();
    let root = std::env::temp_dir().join(format!("rt-specs-gate-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("scripts")).expect("dir");
    for entry in fs::read_dir(repo.join("scripts")).expect("scripts") {
        let path = entry.expect("entry").path();
        if path.is_file() {
            fs::copy(&path, root.join("scripts").join(path.file_name().expect("name"))).expect("copy");
        }
    }
    let spec = root.join("specs/001-fixture");
    fs::create_dir_all(spec.join("contracts")).expect("dir");
    fs::write(spec.join("spec.md"), "# Fixture\n\n- **FR-001**: One.\n- **FR-002**: Two.\n\n- **SC-001**: Done.\n")
        .expect("spec");
    fs::write(spec.join("tasks.md"), "# Tasks\n\n- [ ] T001 `a.rs`: one (FR-001, SC-001)\n").expect("tasks");
    let error = gates::run_all(&mut System, &gates::specs(&root)).expect_err("orphan FR-002");
    assert!(error.contains("check-traceability"), "{error}");
    assert_eq!(gates::run_all(&mut System, &gates::specs(&repo)), Ok(()));
    let _ = fs::remove_dir_all(root);
}
