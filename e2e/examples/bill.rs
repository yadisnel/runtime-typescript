//! The bill of materials of a real program (013 FR-011, SC-005).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use rt_e2e::toolchain::{done, root};
use rt_json_core::{Value, parse};

#[path = "../../crates/rtc-link/tests/schema/mod.rs"]
mod schema;

/// How the name of each crate of the runtime begins in a symbol.
const PREFIX: &[u8] = b"rt_";

/// Checks the bill that `program` has inside, whose project is in `project`: it is the file of the build, the schema of
/// `CycloneDX` takes it, and it has the packages of the lock file and each crate of the runtime with code in the program.
pub fn check(program: &Path, project: &Path) {
    let inside = done(Command::new(program).arg("--rt-sbom")).stdout;
    let file = fs::read(program.with_extension("cdx.json")).expect("the bill of the build");
    assert_eq!(String::from_utf8_lossy(&inside).trim_end(), String::from_utf8_lossy(&file).trim_end());
    let bill = parse(&file).expect("the bill is JSON");
    assert_eq!(schema::errors(&bill), Vec::<String>::new());
    let components = bill.get("components").and_then(Value::as_array).expect("the components");
    let names: BTreeSet<&str> =
        components.iter().map(|component| component.get("name").and_then(Value::as_str).expect("a name")).collect();
    // A project without packages has no lock file.
    let lock = fs::read_to_string(project.join("rt.lock")).unwrap_or_default();
    for name in lock.lines().filter_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"')) {
        assert!(names.contains(name), "the package {name} is not in {names:?}");
    }
    let crates = crates_in(&fs::read(program).expect("the program"));
    assert!(crates.contains("rt-engine") && crates.contains("rt-std-http"), "{crates:?}");
    for name in &crates {
        assert!(names.contains(name.as_str()), "the program has code of {name}, which is not in {names:?}");
    }
    assert!(names.contains("rust-std"), "{names:?}");
}

/// The crates of `crates/` that have a symbol in `program`: a mangled path has the length of a crate before its name.
fn crates_in(program: &[u8]) -> BTreeSet<String> {
    let folders = fs::read_dir(root().join("crates")).expect("the crates");
    let known: BTreeSet<String> =
        folders.map(|folder| folder.expect("a crate").file_name().into_string().expect("a name")).collect();
    let mut found = BTreeSet::new();
    for (at, _) in program.windows(PREFIX.len()).enumerate().filter(|(_, bytes)| *bytes == PREFIX) {
        let digits = program[..at].iter().rev().take_while(|byte| byte.is_ascii_digit()).count();
        let length =
            std::str::from_utf8(&program[at - digits..at]).ok().and_then(|digits| digits.parse::<usize>().ok());
        let name =
            length.and_then(|length| program[at..].get(..length)).and_then(|name| std::str::from_utf8(name).ok());
        found.extend(name.map(|name| name.replace('_', "-")).filter(|name| known.contains(name)));
    }
    found
}
