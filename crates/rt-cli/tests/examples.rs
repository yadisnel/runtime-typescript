//! Every project of `examples/` is accepted as it is, with no `strict::` diagnostic nor any other (003 SC-004).

mod support;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use support::{Project, Ran};

#[test]
fn every_example_is_accepted_and_has_no_warning() {
    let project = Project::app(&[("toolchain/bin/keep", "")]);
    fs::copy(env!("CARGO_BIN_EXE_rt"), project.0.join("toolchain/bin/rt")).expect("the program");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("the repository");
    symlink(root.join("std"), project.0.join("toolchain/std")).expect("the library");
    let entries = fs::read_dir(root.join("examples")).expect("the examples").map(|entry| entry.expect("an entry"));
    let examples: Vec<_> = entries.map(|entry| entry.path()).filter(|path| path.join("rt.toml").is_file()).collect();
    assert!(examples.iter().any(|path| path.ends_with("modules-200")), "{examples:?}");
    for example in examples {
        let checked = project.rt(&format!("check -C {}", example.display()));
        assert!(checked.code == 0 && checked.err.ends_with(": no errors\n"), "{}\n{}", example.display(), checked.err);
        let linted = project.rt(&format!("lint --quiet --deny-warnings -C {}", example.display()));
        assert_eq!(linted, Ran::new(0, "", ""), "{}", example.display());
    }
}
