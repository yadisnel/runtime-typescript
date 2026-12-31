//! A project whose repository has the sources of its packages: a machine that has nothing of them builds it without
//! asking the registry, and the executable has the same bytes.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;
use std::process::Command;

use rt_e2e::toolchain::{Toolchain, done};
use rt_pkg_test::{Registry, manifest};

const MAIN: &str = "import { version } from \"dates\";\n\nconsole.log(version);\n";

#[test]
fn a_project_with_its_packages_is_built_without_the_network() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(place);
    let project = place.join("vendored");
    let _ = fs::remove_dir_all(&project);
    fs::create_dir_all(project.join("src")).expect("the folder of the project");
    let registry = Registry::new();
    registry.publish("zones", "1.2.0", "");
    registry.publish("dates", "2.1.0", "zones = \"^1\"");
    let text = manifest("shop", "1.0.0", "dates = \"2\"") + &registry.table();
    fs::write(project.join("rt.toml"), text).expect("the manifest");
    fs::write(project.join("src/main.ts"), MAIN).expect("the program");
    // Each machine has a cache of its own.
    let rt = |cache: &str, line: &str| {
        let mut command = toolchain.rt();
        command.env("XDG_CACHE_HOME", project.join(cache)).args(line.split_whitespace()).current_dir(&project);
        done(&mut command)
    };
    rt("first", "build");
    let executable = project.join("dist/shop");
    let bytes = fs::read(&executable).expect("the executable");
    let said = done(&mut Command::new(&executable)).stdout;
    rt("first", "vendor");
    assert!(project.join("vendor/dates/src/mod.ts").is_file() && project.join("vendor/zones").is_dir());
    let lock = fs::read(project.join("rt.lock")).expect("the lock");
    assert!(!registry.asked().is_empty(), "the first build asks the registry");

    rt("first", "clean");
    let _ = fs::remove_dir_all(project.join("dist"));
    rt("second", "build --frozen");
    assert_eq!(registry.asked(), Vec::<String>::new());
    assert!(fs::read(&executable).expect("the executable") == bytes, "the second executable has other bytes");
    assert_eq!(done(&mut Command::new(&executable)).stdout, said);
    assert_eq!(fs::read(project.join("rt.lock")).expect("the lock"), lock);
}
