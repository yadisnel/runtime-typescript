//! A build with calls of `comptime` on a system that cannot confine them (015 FR-004): it stops, and runs nothing.
#![cfg(not(target_os = "linux"))]

mod support;
mod toolchain;

use support::{Project, Ran};
use toolchain::install;

const MAIN: &str =
    "const table = comptime(() => [1, 2, 3]);\nexport default { fetch(): number { return table.length; } };\n";

#[test]
fn the_build_stops_at_the_call() {
    let project = Project::app(&[("src/main.ts", MAIN)]);
    install(&project);
    let ran = project.rt("build --target linux-arm64");
    assert_eq!(ran.code, 1, "{}", ran.err);
    assert!(ran.err.contains("error[comptime::sandbox-unavailable]"), "{}", ran.err);
    assert!(ran.err.contains("src/main.ts:1:15") && ran.err.contains("which are of Linux"), "{}", ran.err);
    assert!(!project.0.join("dist").exists());
    assert_eq!(project.rt("check"), Ran::new(0, "", "checked 1 module: no errors\n"));
}
