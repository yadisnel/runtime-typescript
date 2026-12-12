//! The rt corpus of type errors (007 T003, FR-012): each program of `crates/rtc-tests/types/m0` is checked, and the
//! errors must sit where the official compiler at the pinned version reports them (`<name>.expected`, written by
//! that compiler), with a code whose official numbers hold the official one.

use std::path::{Path, PathBuf};

use rtc_syntax::source_map::LineIndex;
use rtc_types::codes::CODES;
use rtc_types::{File, check};

fn programs(milestone: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/types").join(milestone);
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("the corpus")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "ts"))
        .collect();
    out.sort();
    out
}

/// The files of a program: one per `// @filename: <name>` line, or the whole text under the program's own name.
fn files(name: &str, text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.split_inclusive('\n') {
        if let Some(file) = line.trim().strip_prefix("// @filename:") {
            out.push((file.trim().to_owned(), String::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push_str(line);
        } else {
            out.push((name.to_owned(), line.to_owned()));
        }
    }
    out
}

/// `[file:]line:column TS<number>` lines, as the official compiler reported them; the file is the program's own
/// when it has one file.
fn expected(path: &Path, single: &str) -> Vec<(String, u32, u32, u32)> {
    let text = std::fs::read_to_string(path.with_extension("expected")).expect("the expected errors");
    text.lines()
        .map(|line| {
            let (place, number) = line.split_once(" TS").expect("a position and a number");
            let parts: Vec<&str> = place.split(':').collect();
            let (file, row, column) = match parts.as_slice() {
                [file, row, column] => ((*file).to_owned(), *row, *column),
                [row, column] => (single.to_owned(), *row, *column),
                _ => panic!("a position: {line}"),
            };
            (file, row.parse().expect("a line"), column.parse().expect("a column"), number.parse().expect("a number"))
        })
        .collect()
}

#[test]
fn every_m0_program_gets_the_official_errors() {
    let mut failures = Vec::new();
    for path in programs("m0") {
        let text = std::fs::read_to_string(&path).expect("a program");
        let name = path.file_name().expect("a name").to_string_lossy().into_owned();
        let files = files(&name, &text);
        let inputs: Vec<File<'_>> = files.iter().map(|(n, t)| File { name: n, text: t }).collect();
        let checked = check(&inputs);
        let got: Vec<(String, u32, u32, &str)> = checked
            .diagnostics
            .iter()
            .map(|d| {
                let (file, text) = &files[d.file];
                let at = LineIndex::new(text).position(d.start);
                (file.clone(), at.line, at.column, d.code)
            })
            .collect();
        let want = expected(&path, &name);
        let same_places = got.iter().map(|(f, l, c, _)| (f.clone(), *l, *c)).collect::<Vec<_>>()
            == want.iter().map(|(f, l, c, _)| (f.clone(), *l, *c)).collect::<Vec<_>>();
        let same_codes = got.iter().zip(&want).all(|((_, _, _, code), (_, _, _, number))| {
            CODES.iter().any(|c| c.name == *code && (c.official.contains(number) || c.official.is_empty()))
        });
        if !same_places || !same_codes {
            failures.push(format!("{name}: rt {got:?}, official {want:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
