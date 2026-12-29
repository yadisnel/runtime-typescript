//! `crates/rtc-tests/sql/` (036 FR-002): the programs of `accepted/` have no error, and those of `rejected/` have the ones
//! of their `.expected`, a line `line:column code` for each. `module.ts` has the declarations of `rt:sql`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

fn corpus(folder: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/sql").join(folder);
    let entries = fs::read_dir(root).expect("the corpus").map(|entry| entry.expect("a program").path());
    let mut out: Vec<PathBuf> = entries.filter(|path| path.extension().is_some_and(|e| e == "ts")).collect();
    out.sort();
    out
}

/// The errors of a program, `line:column code`.
fn errors(path: &Path) -> String {
    let module = include_str!("../../rtc-tests/sql/module.ts");
    let text = fs::read_to_string(path).expect("a program");
    let linked = |name, text, imports| {
        let parsed = parse_file(str::as_bytes(text), FileKind::Ts);
        assert!(parsed.diagnostics.is_empty(), "{name}: {:?}", parsed.diagnostics);
        Linked { file: File { name, text }, module: parsed.program, imports }
    };
    let modules = vec![
        linked("main.ts", &text, HashMap::from([("rt:sql".to_owned(), 1)])),
        linked("rt:sql/mod.ts", module, HashMap::new()),
    ];
    let mut found = check_linked(modules, "").diagnostics;
    found.sort_by_key(|error| (error.file, error.start));
    let lines = found.iter().map(|error| {
        assert_eq!(error.file, 0, "{}", error.message);
        let before = &text[..error.start as usize];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap_or_default().chars().count() + 1;
        format!("{line}:{column} {}\n", error.code)
    });
    lines.collect()
}

#[test]
fn a_template_of_a_tag_has_no_error() {
    let programs = corpus("accepted");
    assert!(programs.len() > 1);
    for path in programs {
        assert_eq!(errors(&path), "", "{}", path.display());
    }
}

#[test]
fn any_other_text_of_a_query_is_an_error() {
    let programs = corpus("rejected");
    assert!(programs.len() > 1);
    for path in programs {
        let expected = fs::read_to_string(path.with_extension("expected")).unwrap_or_default();
        assert_eq!(errors(&path), expected, "{}", path.display());
    }
}
