//! Compiles the amalgamation of SQLite with the C compiler of the build image (D-051), without a build crate.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const FLAGS: &[&str] = &[
    "-O2",
    "-fPIC",
    "-w",
    // The checked functions of glibc are not in musl, and neither are the names with `64` of its large files, which
    // both targets have in the plain ones.
    "-U_FORTIFY_SOURCE",
    "-DSQLITE_DISABLE_LFS",
    // A statement can close in another thread than its connection.
    "-DSQLITE_THREADSAFE=1",
    "-DSQLITE_DEFAULT_MEMSTATUS=0",
    // A name in double quotes that does not exist is an error, and no text.
    "-DSQLITE_DQS=0",
    "-DSQLITE_LIKE_DOESNT_MATCH_BLOBS",
    // A database of someone else runs no function of the program from its schema, and loads no library.
    "-DSQLITE_TRUSTED_SCHEMA=0",
    "-DSQLITE_OMIT_LOAD_EXTENSION",
    // `rt sql prepare` reads the table and the column that a result comes from (FR-012).
    "-DSQLITE_ENABLE_COLUMN_METADATA",
    "-DSQLITE_ENABLE_FTS5",
    "-DSQLITE_ENABLE_RTREE",
    "-DSQLITE_ENABLE_MATH_FUNCTIONS",
];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=sqlite");
    let out = PathBuf::from(variable("OUT_DIR"));
    let object = out.join("sqlite3.o");
    let library = out.join("librt_sqlite3.a");
    let mut compile = Command::new(tool("CC", "cc", "gcc"));
    compile.args(FLAGS).args(["-c", "sqlite/sqlite3.c", "-o"]).arg(&object);
    if !run(&mut compile) {
        // On a machine without the cross compiler, `cargo check` and Clippy still work, and a program does not link.
        println!("cargo::warning=SQLite is not in this build: there is no C compiler for {}", variable("TARGET"));
        return;
    }
    remove(&library);
    let mut archive = Command::new(tool("AR", "ar", "ar"));
    assert!(run(archive.arg("rcs").arg(&library).arg(&object)), "there is no archiver for {}", variable("TARGET"));
    println!("cargo::rustc-link-search=native={}", out.display());
    println!("cargo::rustc-link-lib=static=rt_sqlite3");
}

fn variable(name: &str) -> String {
    env::var(name).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The tool of the environment, that of the machine, or that of the GNU cross compiler of Debian.
fn tool(name: &str, native: &str, cross: &str) -> String {
    let target = variable("TARGET");
    let own = format!("{name}_{}", target.replace('-', "_"));
    println!("cargo::rerun-if-env-changed={own}");
    if let Ok(tool) = env::var(&own) {
        return tool;
    }
    let [machine, system] = ["ARCH", "OS"].map(|part| variable(&format!("CARGO_CFG_TARGET_{part}")));
    let host = variable("HOST");
    let is_here = host.starts_with(&machine) && host.contains(if system == "macos" { "darwin" } else { &system });
    if is_here { native.to_owned() } else { format!("{machine}-linux-gnu-{cross}") }
}

/// Runs a tool: `false` when it does not exist. One that fails ends the build with its own message.
fn run(command: &mut Command) -> bool {
    match command.status() {
        Ok(status) => {
            assert!(status.success(), "{command:?} failed: {status}");
            true
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => panic!("{command:?}: {error}"),
    }
}

/// An archive that exists would keep its old members.
fn remove(library: &Path) {
    if let Err(error) = std::fs::remove_file(library) {
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{}: {error}", library.display());
    }
}
