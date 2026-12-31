//! What the calls of `comptime` can do in a build: each program asks for something
//! that it does not have, and the build stops with the code of that.
#![cfg(target_os = "linux")]

mod support;
mod toolchain;

use std::fs;
use std::process::{Command, Stdio};

use support::{MANIFEST, Project, Ran};
use toolchain::install;

const BUILD: &str = "build --target linux-arm64";
const TABLE: &str = "[comptime]\nread = [\"data/*.txt\"]\nmemory = \"768MiB\"\ntimeout = \"3s\"\n";

/// A project whose constant is what `closure` gives, with `imports` before it.
fn project(imports: &str, closure: &str) -> Project {
    let main = format!(
        "{imports}\nconst value = comptime({closure});\nexport default {{ fetch(): string {{ return `${{value}}`; }} }};\n"
    );
    let project = Project::app(&[("src/main.ts", &main), ("data/a.txt", "first"), ("secret.txt", "secret")]);
    project.write("rt.toml", format!("{MANIFEST}{TABLE}").as_bytes());
    install(&project);
    for (file, bytes) in [
        ("mod.ts", include_bytes!("../../../std/comptime/mod.ts").as_slice()),
        ("native.ts", include_bytes!("../../../std/comptime/native.ts").as_slice()),
    ] {
        project.write(&format!("toolchain/std/comptime/{file}"), bytes);
    }
    project
}

fn refused(imports: &str, closure: &str, code: &str) {
    let ran = project(imports, closure).rt(BUILD);
    assert_eq!(ran.code, 1, "{closure}: {}", ran.err);
    assert!(ran.err.contains(&format!("error[{code}]")), "{closure}: {}", ran.err);
}

const READ: &str = "import { readText } from \"rt:comptime\";";

#[test]
fn a_file_that_is_not_declared_cannot_be_read() {
    refused(READ, "() => readText(\"secret.txt\")", "comptime::denied-read");
    refused(READ, "() => readText(\"data/../secret.txt\")", "comptime::denied-read");
    refused(READ, "() => { try { return readText(\"secret.txt\"); } catch { return \"\"; } }", "comptime::denied-read");
}

#[test]
fn a_function_without_an_end_is_stopped() {
    let closure = "() => { let n = 1; while (n > 0) n = n === 1 ? 2 : 1; return n; }";
    refused("", closure, "comptime::timeout");
}

#[test]
fn a_function_that_takes_all_the_memory_is_stopped() {
    // Texts of a megabyte and more, so that the memory ends long before the time on a slow machine.
    let closure = "() => { const all: string[] = []; \
                   while (all.length >= 0) all.push(`${all.length}`.repeat(1 << 20)); return all.length; }";
    refused("", closure, "comptime::memory");
}

#[test]
fn a_memory_without_room_for_the_worker_is_told() {
    let project = project("", "() => 1");
    project.write("rt.toml", format!("{MANIFEST}[comptime]\nmemory = \"128MiB\"\n").as_bytes());
    let ran = project.rt(BUILD);
    assert!(ran.code == 1 && ran.err.contains("error[comptime::memory]"), "{}", ran.err);
}

#[test]
fn an_error_and_the_clock_stop_the_build() {
    let closure = "(): number => { throw new Error(\"no table\"); }";
    refused("", closure, "comptime::threw");
    refused("", "() => Date.now()", "comptime::denied-clock");
}

#[test]
fn a_check_does_not_run_the_calls() {
    let project = project("", "(): number => { throw new Error(\"no table\"); }");
    assert_eq!(project.rt("check"), Ran::new(0, "", "checked 1 module: no errors\n"));
}

#[test]
fn the_results_come_from_the_cache_until_a_file_changes() {
    let project = project(READ, "() => readText(\"data/a.txt\")");
    let explained = |expected: &str| {
        let Ran { code, out, err } = project.rt(&format!("{BUILD} --explain-comptime"));
        assert_eq!((code, &*out), (0, &*format!("src/main.ts:2:15  {expected}\n  file data/a.txt\n")), "{err}");
    };
    explained("evaluated");
    explained("cache");
    let ran = project.rt(BUILD);
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(project.rt(BUILD).err.contains("is up to date"));
    project.write("data/a.txt", b"second");
    assert!(project.rt(BUILD).err.contains("built `dist/app`"));
    project.write("data/a.txt", b"third");
    explained("evaluated");
}

#[test]
fn a_build_goes_on_when_another_rt_takes_the_place_of_its_own() {
    let project = project("", "() => 1 + 1");
    let program = project.0.join("toolchain/bin/rt");
    let mut command = Command::new(&program);
    command.args(BUILD.split_whitespace()).current_dir(&project.0).env("XDG_CACHE_HOME", project.0.join("user-cache"));
    let build = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("rt runs");
    fs::remove_file(&program).expect("rt was there");
    let ran = Ran::of(&build.wait_with_output().expect("the end of the build"));
    assert_eq!(ran.code, 0, "{}", ran.err);
}
