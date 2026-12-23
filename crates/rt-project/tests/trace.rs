//! What a build asked about the files, asked again (018 FR-010).

use rt_project::trace::{Trace, Traced};
use rtc_resolve::provider::{MemoryProvider, SourceProvider as _};

fn files(all: &[(&str, &str)]) -> MemoryProvider {
    let mut files = MemoryProvider::default();
    for (path, text) in all {
        files.insert_file(path, text.as_bytes().to_vec());
    }
    files
}

const WRITTEN: [&str; 2] = ["/app/dist", "/app/.rt"];

fn written() -> Vec<String> {
    WRITTEN.map(str::to_owned).to_vec()
}

/// What a build asks that reads `main.ts`, looks for `name.ts` beside it and lists the folder of the project.
fn asked(files: &MemoryProvider) -> Trace {
    let written = written();
    let traced = Traced::new(files, &written);
    let _ = (traced.read("/app/main.ts"), traced.read("/app/name.ts"), traced.entries("/app"));
    let _ = (traced.entries("/none"), traced.real_path("/app/main.ts"), traced.real_path("/none"));
    traced.finish()
}

const APP: [(&str, &str); 2] = [("/app/main.ts", "a"), ("/app/other.ts", "b")];

#[test]
fn the_same_answers_hold() {
    let trace = asked(&files(&APP));
    assert!(trace.holds(&files(&APP), &written()));
    let elsewhere = [APP[0], APP[1], ("/lib/other.ts", "c")];
    assert!(trace.holds(&files(&elsewhere), &written()), "nothing asked about that folder");
    assert!(trace.holds(&files(&[APP[0], ("/app/other.ts", "z")]), &written()), "nothing read that file");
}

#[test]
fn a_file_that_changes_appears_or_goes_breaks_it() {
    let trace = asked(&files(&APP));
    let changes: [&[(&str, &str)]; 5] = [
        &[("/app/main.ts", "z"), APP[1]],
        &[APP[0]],
        &[APP[0], APP[1], ("/app/name.ts", "")],
        &[APP[0], APP[1], ("/app/new.ts", "")],
        &[APP[0], APP[1], ("/none/a.ts", "")],
    ];
    for change in changes {
        assert!(!trace.holds(&files(change), &written()), "{change:?}");
    }
}

#[test]
fn a_file_that_becomes_a_folder_breaks_it() {
    let trace = asked(&files(&APP));
    assert!(!trace.holds(&files(&[APP[0], ("/app/other.ts/in.ts", "b")]), &written()));
}

#[test]
fn what_the_build_writes_is_not_looked_at() {
    let trace = asked(&files(&APP));
    let after = [APP[0], APP[1], ("/app/dist/app", "ELF"), ("/app/.rt/cache/x", "")];
    assert!(trace.holds(&files(&after), &written()));
    assert!(!trace.holds(&files(&after), &[]), "the same names in a build that writes elsewhere");
}

#[test]
fn a_trace_is_read_as_it_was_written() {
    let trace = asked(&files(&APP));
    let bytes = trace.encode();
    assert_eq!(Trace::decode(&bytes), Some(trace));
    assert_eq!(Trace::decode(&[]), Some(Trace::default()));
    assert_eq!(Trace::decode(&bytes[..bytes.len() - 1]), None);
    assert_eq!(Trace::decode(&[9; 40]), None);
    let not_text = [&[0][..], &[1; 32], &[0xff, 0]].concat();
    assert_eq!(Trace::decode(&not_text), None);
}
