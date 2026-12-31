//! In every file of the repository that parses, formatting gives the same program with the same
//! comments, and formatting again changes nothing. `format` checks the program and the comments itself.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{panic, thread};

use rt_fmt::{Failure, FileKind, format};
use rtc_syntax::parse::PARSER_STACK;

const THREADS: usize = 3;
const COLUMNS: usize = 100;

fn collect(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder of the corpus") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            collect(&path, found);
        } else if path.extension().is_some_and(|e| e == "ts" || e == "tsx" || e == "mts") {
            found.push(path);
        }
    }
}

fn kind(path: &Path) -> FileKind {
    let name = path.to_string_lossy();
    if name.ends_with(".tsx") {
        FileKind::Tsx
    } else if name.ends_with(".d.ts") {
        FileKind::Dts
    } else {
        FileKind::Ts
    }
}

/// What is wrong with a file, or whether it was formatted.
fn check(path: &Path) -> Result<bool, String> {
    let Ok(text) = String::from_utf8(fs::read(path).expect("a file")) else { return Ok(false) };
    let once = match format(&text, kind(path)) {
        Ok(once) => once,
        Err(Failure::Syntax(_)) => return Ok(false),
        Err(Failure::Changed) => return Err("another program".to_owned()),
    };
    let twice = format(&once, kind(path)).map_err(|e| format!("the new text does not format: {e:?}"))?;
    if once == twice {
        return Ok(true);
    }
    let differing = once.lines().zip(twice.lines()).find(|(a, b)| a != b);
    Err(format!("the second time changes {differing:?}"))
}

fn sweep(roots: &[&str], least: usize) {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for root in roots {
        collect(&repository.join(root), &mut files);
    }
    files.sort();
    let next = AtomicUsize::new(0);
    let run = || {
        let mut formatted = 0;
        let mut wrong = Vec::new();
        while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            let checked = panic::catch_unwind(|| check(path)).unwrap_or_else(|_| Err("a panic".to_owned()));
            match checked {
                Ok(done) => formatted += usize::from(done),
                Err(why) => wrong.push(format!("{}: {why}", path.display())),
            }
        }
        (formatted, wrong)
    };
    let results: Vec<_> = thread::scope(|scope| {
        let spawn = |_| thread::Builder::new().stack_size(2 * PARSER_STACK).spawn_scoped(scope, run).expect("a thread");
        let threads: Vec<_> = (0..THREADS).map(spawn).collect();
        threads.into_iter().map(|t| t.join().expect("no panic")).collect()
    });
    let formatted: usize = results.iter().map(|(n, _)| n).sum();
    let mut wrong: Vec<String> = results.into_iter().flat_map(|(_, wrong)| wrong).collect();
    wrong.sort();
    assert!(wrong.is_empty(), "{} files:\n{}", wrong.len(), wrong.join("\n"));
    assert!(formatted >= least, "only {formatted} files were formatted");
}

#[test]
fn the_sources_of_the_repository_keep_their_program() {
    let roots = ["std", "registry", "examples", "e2e", "crates/rt-project", "crates/rtc-tests", "crates/rt-cli"];
    sweep(&roots, 500);
}

#[test]
fn the_conformance_corpus_of_typescript_keeps_its_program() {
    sweep(&["crates/rtc-swc/tests"], 4000);
}

#[test]
fn long_lines_are_broken_wherever_the_grammar_lets_them() {
    let statement =
        "export const total = compute(firstArgument, secondArgument, [alpha, beta, gamma], { key: value, other });";
    let formatted = format(&format!("{statement}\n"), FileKind::Ts).expect("it parses");
    assert!(formatted.lines().all(|line| line.len() <= COLUMNS), "{formatted}");
}
