//! The boundaries of a package are for the compiler alone: the executable is the same with them and without them (059
//! FR-015).

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;

use rt_e2e::toolchain::{Toolchain, done};

const BOUNDARIES: &str = r#"
[boundaries]
layers = [{ name = "all", path = "src/**" }]
rules = [{ from = "all", deny = ["rt:sql"] }]
"#;

// covers 059/FR-015
#[test]
fn an_executable_has_nothing_of_the_boundaries() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let executable = toolchain.example("hello", &folder.join("boundaries"));
    let without = fs::read(&executable).expect("the executable");
    let project = folder.join("boundaries/hello");
    let manifest = project.join("rt.toml");
    let text = fs::read_to_string(&manifest).expect("the manifest");
    fs::write(&manifest, text + BOUNDARIES).expect("the manifest");
    fs::remove_file(&executable).expect("the executable");
    done(toolchain.rt().arg("build").current_dir(&project));
    assert!(fs::read(&executable).expect("the executable") == without, "the bytes are others");
}
