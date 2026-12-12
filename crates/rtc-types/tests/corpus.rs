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

/// `line:column TS<number>` lines, as the official compiler reported them.
fn expected(path: &Path) -> Vec<(u32, u32, u32)> {
    let text = std::fs::read_to_string(path.with_extension("expected")).expect("the expected errors");
    text.lines()
        .map(|line| {
            let (place, number) = line.split_once(" TS").expect("a position and a number");
            let (row, column) = place.split_once(':').expect("a line and a column");
            (row.parse().expect("a line"), column.parse().expect("a column"), number.parse().expect("a number"))
        })
        .collect()
}

#[test]
fn every_m0_program_gets_the_official_errors() {
    let mut failures = Vec::new();
    for path in programs("m0") {
        let text = std::fs::read_to_string(&path).expect("a program");
        let name = path.file_name().expect("a name").to_string_lossy().into_owned();
        let checked = check(&[File { name: &name, text: &text }]);
        let index = LineIndex::new(&text);
        let got: Vec<(u32, u32, &str)> = checked
            .diagnostics
            .iter()
            .map(|d| {
                let at = index.position(d.start);
                (at.line, at.column, d.code)
            })
            .collect();
        let want = expected(&path);
        let positions = |list: Vec<(u32, u32)>| list;
        let same_places = positions(got.iter().map(|(l, c, _)| (*l, *c)).collect())
            == positions(want.iter().map(|(l, c, _)| (*l, *c)).collect());
        let same_codes = got.iter().zip(&want).all(|((_, _, code), (_, _, number))| {
            CODES.iter().any(|c| c.name == *code && (c.official.contains(number) || c.official.is_empty()))
        });
        if !same_places || !same_codes {
            failures.push(format!("{name}: rt {got:?}, official {want:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
