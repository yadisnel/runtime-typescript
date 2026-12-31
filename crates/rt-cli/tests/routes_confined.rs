//! What a build makes of a project with files in `src/routes/`: the tables of its router are results of `comptime`, which
//! a confined process gives.
#![cfg(target_os = "linux")]

mod support;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use support::{Project, Ran};

const SERVER: &str = "import { query, type Ctx } from \"rt:http\";
export const list = query((_: Ctx, from: i32): string[] => [\"Ana\"].slice(from));
export const total = (): number => 1;
";
const ROUTE: &str = "import { total } from \"../people.server.ts\";
export const GET = (): Response => new Response(`${total()}`);
";

/// A project with a toolchain that has the standard library of the repository.
fn project() -> Project {
    let project = Project::app(&[("src/routes/index.ts", ROUTE), ("src/people.server.ts", SERVER)]);
    project.write("toolchain/bin/keep", b"");
    fs::copy(env!("CARGO_BIN_EXE_rt"), project.0.join("toolchain/bin/rt")).expect("the program");
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    symlink(library, project.0.join("toolchain/std")).expect("the library");
    project
}

#[test]
fn a_program_with_routes_and_functions_is_lowered() {
    let project = project();
    assert_eq!(project.rt("check --quiet"), Ran::new(0, "", ""));
    let ran = project.rt("build --emit ir");
    assert_eq!((ran.code, &*ran.err), (0, ""));
    let written = ran.out.lines().find(|path| path.contains("functions")).expect("the module of the functions");
    let text = fs::read_to_string(project.0.join(written)).expect("the module");
    assert!(text.contains("withFunctions"), "{text}");
}

#[test]
fn the_tables_of_the_router_are_constants_that_the_build_makes() {
    let project = project();
    let ran = project.rt("build --emit ir");
    assert_eq!((ran.code, &*ran.err), (0, ""));
    let written = ran.out.lines().find(|path| path.contains("application")).expect("the module of the router");
    let text = fs::read_to_string(project.0.join(written)).expect("the module");
    assert!(text.contains("= load_constant "), "{text}");
    assert!(!text.contains("#@comptime"), "{text}");
    // The project has no call of its own.
    assert_eq!(project.rt("build --explain-comptime"), Ran::new(0, "", ""));
}
