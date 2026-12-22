//! `rt debug` (017 T005, FR-008) with a debugger that prints its arguments: what it is asked to load, and what it says
//! when something is missing.

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::process::Command;

use support::{Project, Ran};

/// A project with a toolchain of its own and two debuggers in `bin`.
fn project() -> Project {
    let project = Project::app(&[
        ("dist/app", ""),
        ("src/main.ts", ""),
        ("toolchain/debug/rt_gdb.py", ""),
        ("toolchain/debug/rt_lldb.py", ""),
    ]);
    let rt = fs::read(env!("CARGO_BIN_EXE_rt")).expect("rt");
    project.write("toolchain/bin/rt", &rt);
    let script = b"#!/bin/sh\necho \"${0##*/}\"\nfor word in \"$@\"; do echo \"[$word]\"; done\nexit 7\n";
    for name in ["gdb", "lldb"] {
        project.write(&format!("bin/{name}"), script);
    }
    for name in ["toolchain/bin/rt", "bin/gdb", "bin/lldb"] {
        fs::set_permissions(project.0.join(name), fs::Permissions::from_mode(0o755)).expect("executable");
    }
    project
}

/// Runs `rt` with the words of `line`, and with only `path` where the debuggers are.
fn debug(project: &Project, path: &str, line: &str) -> Ran {
    let mut command = Command::new(project.0.join("toolchain/bin/rt"));
    command.args(line.split_whitespace()).current_dir(project.0.join("src"));
    Ran::of(&command.env("PATH", project.0.join(path)).output().expect("rt runs"))
}

#[test]
fn the_debugger_has_the_printers_the_sources_and_the_program() {
    let project = project();
    let folder = project.0.canonicalize().expect("the folder");
    let folder = folder.display();
    let ran = debug(&project, "bin", "debug ../dist/app -- --port 80");
    let expected = format!(
        "gdb\n[-q]\n[-iex]\n[directory {folder}]\n[-iex]\n[source {folder}/toolchain/debug/rt_gdb.py]\n[--args]\n\
         [{folder}/dist/app]\n[--port]\n[80]\n"
    );
    assert_eq!(ran, Ran::new(7, &expected, ""));
    let ran = debug(&project, "bin", "debug --lldb ../dist/app -- --port 80");
    let expected = format!(
        "lldb\n[-O]\n[command script import \"{folder}/toolchain/debug/rt_lldb.py\"]\n[-O]\n\
         [settings set target.source-map . \"{folder}\"]\n[--]\n[{folder}/dist/app]\n[--port]\n[80]\n"
    );
    assert_eq!(ran, Ran::new(7, &expected, ""));
}

#[test]
fn it_says_what_is_missing() {
    let project = project();
    let folder = project.0.canonicalize().expect("the folder");
    let needs = "error: `rt debug` needs an executable, such as `dist/app`\n\nSee `rt help debug`.\n";
    assert_eq!(project.rt("debug"), Ran::new(2, "", needs));
    let gone = "error: cannot debug `gone`: No such file or directory (os error 2)\n";
    assert_eq!(project.rt_in("src", "debug gone"), Ran::new(3, "", gone));
    let installed = "error: `gdb` is not installed or is not in PATH\n";
    assert_eq!(debug(&project, "dist", "debug ../dist/app"), Ran::new(3, "", installed));
    let script = folder.join("toolchain/debug/rt_lldb.py");
    fs::remove_file(&script).expect("removed");
    let lacks = format!("error: the toolchain lacks `{}`\n", script.display());
    assert_eq!(project.rt("debug --lldb dist/app"), Ran::new(3, "", &lacks));
}

#[test]
fn without_a_project_the_sources_are_in_the_current_folder() {
    let project = project();
    fs::remove_file(project.0.join("rt.toml")).expect("removed");
    let ran = debug(&project, "bin", "debug ../dist/app");
    let folder = project.0.canonicalize().expect("the folder");
    assert!(ran.out.contains(&format!("[directory {}/src]\n", folder.display())), "{}", ran.out);
}
