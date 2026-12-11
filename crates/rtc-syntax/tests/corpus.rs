//! The syntax corpus of 006 T002 (`crates/rtc-tests/syntax`): each erroneous file parses to the diagnostics its
//! `.expected` file lists, one `code line:column` per line, the column in UTF-16 units from 1 (FR-003, FR-004). The
//! files put each error after LF, CRLF and CR line breaks, a byte order mark, characters of several bytes and tabs.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use rtc_syntax::ext::{ModuleKind, classify};
use rtc_syntax::parse::{PARSER_STACK, Parsed, parse_file};
use rtc_syntax::source_map::LineIndex;

/// Parses on a thread with the parser's stack, as the module graph does.
fn parse(bytes: Vec<u8>, path: &str) -> Parsed {
    let ModuleKind::Source(kind) = classify(path) else { panic!("{path} is not a source file") };
    std::thread::Builder::new()
        .stack_size(PARSER_STACK)
        .spawn(move || parse_file(&bytes, kind))
        .expect("a parser thread")
        .join()
        .expect("no panic")
}

/// The diagnostics of a file as the `.expected` files write them.
fn lines(bytes: &[u8], parsed: &Parsed) -> String {
    let text = String::from_utf8_lossy(bytes);
    let index = LineIndex::new(&text);
    let mut out = String::new();
    for d in &parsed.diagnostics {
        let at = index.position(d.start);
        writeln!(out, "{} {}:{}", d.code, at.line, at.column).expect("a string");
    }
    out
}

#[test]
fn every_file_of_the_corpus_gives_its_expected_diagnostics() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/syntax");
    let mut files: Vec<_> = fs::read_dir(&dir).expect("the corpus").map(|e| e.expect("an entry").path()).collect();
    files.sort();
    let mut checked = 0;
    let mut wrong = Vec::new();
    for path in files.iter().filter(|p| p.extension().is_some_and(|e| e != "expected")) {
        let name = path.file_name().and_then(|n| n.to_str()).expect("a name").to_owned();
        let expected = fs::read_to_string(path.with_extension("expected")).expect("an expected file");
        let bytes = fs::read(path).expect("a file");
        let got = lines(&bytes, &parse(bytes.clone(), &name));
        if got != expected {
            wrong.push(format!("{name}: expected {expected:?}, got {got:?}"));
        }
        checked += 1;
    }
    assert!(checked >= 200, "{checked} files");
    assert!(wrong.is_empty(), "{} of {checked} files differ:\n{}", wrong.len(), wrong.join("\n"));
}
