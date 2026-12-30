//! The log of an executable: the entries of every core, those of `console`, the files and the end of the program.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::LazyLock;

use rt_e2e::toolchain::{Toolchain, done};

/// How many entries and how many lines each of the two cores writes.
const ENTRIES: usize = 500;
/// The bytes of a file before another one takes its place.
const MAX_BYTES: u64 = 20_000;

static PROGRAM: LazyLock<PathBuf> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    Toolchain::install(folder).program("logs", &folder.join("logs"))
});

/// The program with these levels.
fn run(levels: &str) -> Command {
    let mut command = Command::new(&*PROGRAM);
    command.env("RT_LOG", format!("info,{levels}")).env("RT_CORES", "2");
    command
}

fn lines(output: &Output) -> Vec<String> {
    String::from_utf8_lossy(&output.stdout).lines().map(str::to_owned).collect()
}

/// The entries of `lines` that `core` wrote, in order.
fn entries(lines: &[String], core: usize) -> Vec<String> {
    let end = |entry| format!(r#""level":"info","msg":"entry","module":"app","core":{core},"entry":{entry}}}"#);
    let found = (0..ENTRIES).filter_map(|entry| lines.iter().find(|line| line.ends_with(&end(entry))));
    found.cloned().collect()
}

// covers 038/FR-002, 038/FR-004, 038/FR-008
#[test]
fn the_program_ends_after_the_last_line_of_every_core() {
    let output = done(&mut run("quiet=error"));
    let lines = lines(&output);
    assert_eq!(lines.len(), 4 * ENTRIES);
    for core in 0..2 {
        assert_eq!(entries(&lines, core).len(), ENTRIES);
        // The entries and the lines of `console` of one core keep their order.
        let own: Vec<&String> = lines
            .iter()
            .filter(|line| line.starts_with(&format!("line {core} ")) || line.contains(&format!(r#""core":{core},"#)))
            .collect();
        for (at, pair) in own.chunks(2).enumerate() {
            assert!(pair[0].ends_with(&format!(r#""entry":{at}}}"#)), "{}", pair[0]);
            assert_eq!(*pair[1], format!("line {core} {at}"));
        }
    }
}

// covers 038/FR-007
#[test]
fn a_fatal_entry_is_the_last_one_and_the_code_is_1() {
    let output = run("quiet=error,fatal=debug").output().expect("the program runs");
    assert_eq!(output.status.code(), Some(1));
    let lines = lines(&output);
    assert_eq!(lines.len(), 4 * ENTRIES + 1);
    let last = lines.last().expect("a line");
    assert!(last.contains(r#""level":"fatal","msg":"the end""#) && last.contains(r#""message":"no disk""#), "{last}");
}

// covers 038/FR-006
#[test]
fn a_file_is_replaced_before_it_is_too_long_and_two_old_ones_stay() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("logs-files");
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder of the run before");
    }
    fs::create_dir_all(&folder).expect("a folder");
    let output = done(run("files=debug").current_dir(&folder));
    assert!(lines(&output).iter().all(|line| line.starts_with("line ")));
    let mut names: Vec<String> = fs::read_dir(&folder)
        .expect("the files")
        .map(|entry| entry.expect("a file").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["app.log", "app.log.1", "app.log.2"]);
    for name in names {
        let path = folder.join(name);
        assert!(fs::metadata(&path).expect("a file").len() <= MAX_BYTES, "{}", path.display());
        assert!(fs::read_to_string(&path).expect("a text").lines().all(|line| line.ends_with('}')));
    }
}
