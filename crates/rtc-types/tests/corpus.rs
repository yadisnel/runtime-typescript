//! The rt corpus of type errors: each program of `crates/rtc-tests/types/m0` is checked, and the
//! errors must sit where the official compiler at the pinned version reports them (`<name>.expected`, written by
//! that compiler), with a code whose official numbers hold the official one.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

mod support;

use support::{files, programs};

use rtc_syntax::source_map::LineIndex;
use rtc_types::codes::{CODES, STRICT_OFFICIAL};
use rtc_types::{File, check};

/// Rules of rt over programs that the official compiler takes. The programs of the corpus have them beside its errors.
/// One that has an official number in other places is compared there.
const ONLY_OF_RT: [&str; 9] = [
    "strict::class-value",
    "strict::dynamic-key",
    "strict::function-constant",
    "strict::generic-member",
    "strict::global-object",
    "strict::inherited-member",
    "strict::method-write",
    "strict::tuple-as-array",
    "strict::tuple-size",
];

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
    check_milestone("m0");
}

#[test]
fn every_m1_program_gets_the_official_errors() {
    check_milestone("m1");
}

#[test]
fn every_m3_program_gets_the_official_errors() {
    check_milestone("m3");
}

/// Checks each program of a milestone, several at a time.
fn check_milestone(milestone: &str) {
    let programs = programs(milestone);
    let threads = std::env::var("RUST_TEST_THREADS").ok().and_then(|threads| threads.parse().ok());
    let threads = threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, usize::from));
    let next = AtomicUsize::new(0);
    let of_one_thread = || {
        let paths = std::iter::from_fn(|| programs.get(next.fetch_add(1, Ordering::Relaxed)));
        paths.filter_map(|path| difference(path)).collect::<Vec<_>>()
    };
    let failures: Vec<String> = std::thread::scope(|scope| {
        let all: Vec<_> = (0..threads).map(|_| scope.spawn(of_one_thread)).collect();
        all.into_iter().flat_map(|thread| thread.join().expect("a thread that checks")).collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What the errors of a program are, when they are not the official ones.
fn difference(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).expect("a program");
    let name = path.file_name().expect("a name").to_string_lossy().into_owned();
    let files = files(&name, &text);
    let inputs: Vec<File<'_>> = files.iter().map(|(n, t)| File { name: n, text: t }).collect();
    let checked = check(&inputs);
    let mut got: Vec<(String, u32, u32, &str, u32)> = checked
        .diagnostics
        .iter()
        .filter(|d| d.official != 0 || !ONLY_OF_RT.contains(&d.code))
        .map(|d| {
            let (file, text) = &files[d.file];
            let at = LineIndex::new(text).position(d.start);
            // The official compiler reports a file named from the root (`/main.ts`) without the slash.
            (file.trim_start_matches('/').to_owned(), at.line, at.column, d.code, d.official)
        })
        .collect();
    got.sort_by(|a, b| (&a.0, a.1, a.2).cmp(&(&b.0, b.1, b.2)));
    let mut want = expected(path, &name);
    want.sort_by(|a, b| (&a.0, a.1, a.2).cmp(&(&b.0, b.1, b.2)));
    let same_places = got.iter().map(|(f, l, c, _, _)| (f.clone(), *l, *c)).collect::<Vec<_>>()
        == want.iter().map(|(f, l, c, _)| (f.clone(), *l, *c)).collect::<Vec<_>>();
    // A diagnostic that carries the official number must carry the right one; the others fit their code's row.
    // Several at one place pair in any order: each takes a number of that place no other has taken.
    let fits = |code: &str, official: u32, number: u32| {
        if official == 0 {
            CODES.iter().any(|c| c.name == code && c.official.contains(&number))
                || STRICT_OFFICIAL.iter().any(|(c, n)| *c == code && *n == number)
        } else {
            official == number
        }
    };
    let mut taken = vec![false; want.len()];
    let same_codes = got.iter().all(|(file, line, column, code, official)| {
        let slot = want.iter().enumerate().position(|(i, (f, l, c, number))| {
            !taken[i] && f == file && l == line && c == column && fits(code, *official, *number)
        });
        slot.inspect(|i| taken[*i] = true).is_some()
    });
    let is_same = same_places && same_codes;
    (!is_same).then(|| format!("{name}: rt {got:?}, official {want:?}"))
}
