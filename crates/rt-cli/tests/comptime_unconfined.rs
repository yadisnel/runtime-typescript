//! A build with calls of `comptime` on a system that cannot confine them: it stops, and runs nothing. `--emit` builds
//! nothing, so it writes the program with its calls.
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

#[test]
fn emit_writes_the_calls_and_runs_none() {
    // The build would stop if it ran.
    let main = MAIN.replace("[1, 2, 3]", "[1, 2, 3].map((one): number => { throw new Error(`${one}`); })");
    let project = Project::app(&[("src/main.ts", &main)]);
    for form in ["ir", "clif"] {
        let ran = project.rt(&format!("build --emit {form}"));
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(ran.err.starts_with("warning: ") && ran.err.contains("`comptime`"), "{}", ran.err);
        assert_eq!(ran.err.lines().count(), 1, "{}", ran.err);
        let written = ran.out.lines().find(|path| path.contains("main")).expect("the module");
        let text = std::fs::read_to_string(project.0.join(written)).expect("the module");
        assert!(text.contains("@comptime"), "{text}");
    }
}
