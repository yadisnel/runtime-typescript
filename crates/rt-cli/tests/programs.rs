//! Every program of the system tests and every example compiles, up to the code of Cranelift. The system tests build them
//! only on Linux, and this finds on any machine the ones that the compiler refuses.

mod support;

use std::collections::VecDeque;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;

use support::{Project, Ran};

/// The folders with a program in each of their folders.
const PLACES: [&str; 2] = ["e2e/programs", "examples"];
/// The files that a system test puts in a program before it builds it, each with its place in [`FONTS`].
const ADDED: [(&str, &str, &str); 3] = [
    ("e2e/programs/social", "assets/latin.ttf", "rb_custom/PT_Sans-Caption-Web-Regular.ttf"),
    ("e2e/programs/social", "assets/arabic.ttf", "text-rendering-tests/ArefRuqaa-Wasm.ttf"),
    ("e2e/programs/social", "assets/chinese.otf", "rb_custom/NotoSansCJK.subset1.otf"),
];
const FONTS: &str = "crates/rt-raster/tests/shape/fonts";
/// What a build or a package manager leaves in a project, which is not of its source.
const MADE: [&str; 4] = [".rt", "dist", "node_modules", "target"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("the repository")
}

/// The folders of the programs, from the root of the repository.
fn programs() -> VecDeque<String> {
    let mut found = Vec::new();
    for place in PLACES {
        for entry in fs::read_dir(root().join(place)).expect("the programs") {
            let entry = entry.expect("an entry");
            if entry.path().join("rt.toml").is_file() {
                found.push(format!("{place}/{}", entry.file_name().to_string_lossy()));
            }
        }
    }
    found.sort();
    found.into()
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("the folder");
    for entry in fs::read_dir(from).expect("a folder") {
        let entry = entry.expect("an entry");
        let (path, name) = (entry.path(), entry.file_name());
        if path.is_dir() {
            if !MADE.iter().any(|made| name == *made) {
                copy(&path, &to.join(name));
            }
        } else {
            fs::copy(&path, to.join(name)).expect("the file");
        }
    }
}

/// How many programs are compiled at once: the compiler uses a core and a part of another.
fn workers() -> usize {
    thread::available_parallelism().map_or(1, |cores| cores.get().div_ceil(2))
}

/// What the compiler says of `program` when it refuses it.
fn refusal(project: &Project, program: &str) -> Option<String> {
    let folder = project.0.join(program);
    // What a build writes stays out of the repository.
    copy(&root().join(program), &folder);
    for (_, file, font) in ADDED.iter().filter(|(of, ..)| *of == program) {
        project.write(&format!("{program}/{file}"), &fs::read(root().join(FONTS).join(font)).expect("a font"));
    }
    let ran = project.rt(&format!("build --emit clif -C {program}"));
    fs::remove_dir_all(&folder).expect("the copy");
    let is_right = ran.code == 0 && ran.out.contains(".rt/clif/");
    (!is_right).then(|| format!("{program}\n{}", ran.err))
}

#[test]
fn every_program_of_the_system_tests_and_every_example_compiles() {
    let project = Project::app(&[("toolchain/bin/keep", ""), ("src/main.ts", "export const one = 1;\n")]);
    fs::copy(env!("CARGO_BIN_EXE_rt"), project.0.join("toolchain/bin/rt")).expect("the program");
    symlink(root().join("std"), project.0.join("toolchain/std")).expect("the library");
    assert_eq!(project.rt("check --quiet"), Ran::new(0, "", ""), "the toolchain of the test");
    let programs = programs();
    for place in PLACES {
        assert!(programs.iter().any(|program| program.starts_with(place)), "{place} has no program");
    }
    let (left, refused) = (Mutex::new(programs), Mutex::new(Vec::new()));
    thread::scope(|scope| {
        for _ in 0..workers() {
            scope.spawn(|| {
                loop {
                    let next = left.lock().expect("the programs").pop_front();
                    let Some(program) = next else { return };
                    let refusal = refusal(&project, &program);
                    refused.lock().expect("the refusals").extend(refusal);
                }
            });
        }
    });
    let refused = refused.into_inner().expect("the refusals");
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}
