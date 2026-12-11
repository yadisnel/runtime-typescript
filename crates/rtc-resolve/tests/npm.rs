//! The npm notes of `module::not-declared` (006 FR-007, T010) and the check that every `rt:` module the table suggests
//! is a module of the toolchain: while `std/` is being written, a module of a contract of the specifications.

use std::fs;
use std::path::Path;

use rtc_resolve::codes;
use rtc_resolve::npm::{alternatives, entries, is_top, note};
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::{Context, ModuleRef, Root, resolve};

#[test]
fn the_table_reads_whole_and_matches_the_contract() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let table = fs::read_to_string(root.join("data/npm-alternatives.toml")).expect("the table");
    let lines = table.lines().filter(|l| l.starts_with('"')).count();
    assert_eq!(entries().count(), lines, "every line parses");
    let contract = fs::read_to_string(root.join("../../specs/006-parser-and-modules/contracts/npm-alternatives.md"))
        .expect("contract");
    for (package, suggestions) in entries() {
        let row = contract
            .lines()
            .find(|l| l.contains(&format!("`{package}`")))
            .unwrap_or_else(|| panic!("{package} in the contract"));
        for s in &suggestions {
            let first = s.split_whitespace().next().expect("a word");
            assert!(row.contains(first), "{package}: {s} in {row}");
        }
    }
}

/// The `rt:` modules the specifications give a contract to.
fn specified_modules() -> Vec<String> {
    let specs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../specs");
    let mut modules = Vec::new();
    for spec in fs::read_dir(specs).expect("specs").flatten() {
        let Ok(contracts) = fs::read_dir(spec.path().join("contracts")) else { continue };
        for file in contracts.flatten() {
            let text = fs::read_to_string(file.path()).expect("a contract");
            let title = text.lines().next().unwrap_or_default();
            if title.starts_with("# Contract:") {
                modules.extend(title.split('`').skip(1).step_by(2).filter(|t| t.starts_with("rt:")).map(str::to_owned));
            }
        }
    }
    modules
}

#[test]
fn every_suggested_rt_module_is_specified() {
    let modules = specified_modules();
    assert!(modules.len() > 30, "{modules:?}");
    for (package, suggestions) in entries() {
        for s in suggestions.iter().filter(|s| s.starts_with("rt:")) {
            let module = s.split_whitespace().next().expect("a word");
            assert!(modules.iter().any(|m| m == module), "{package}: {module} has no contract");
        }
    }
}

#[test]
fn notes_name_the_alternative_or_say_npm_is_not_used() {
    assert_eq!(alternatives("lodash").expect("lodash")[0], "rt:collections");
    assert!(is_top("semver") && is_top("lodash") && !is_top("fechas") && !is_top("# The 500"));
    let lodash = note("lodash").expect("a note");
    assert!(lodash.contains("rt does not use npm packages") && lodash.contains("rt:collections"), "{lodash}");
    let pg = note("pg").expect("in the table, not in the top 500");
    assert!(pg.contains("rt:postgres"), "{pg}");
    let semver = note("semver").expect("in the top 500, not in the table");
    assert!(semver.contains("look for an `rt:` module"), "{semver}");
    assert_eq!(note("fechas"), None);
}

#[test]
fn not_declared_carries_the_note() {
    let mut provider = MemoryProvider::default();
    provider.insert_file("/p/src/main.ts", Vec::new());
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let from = ModuleRef { root: Root::Project, path: "src/main.ts".to_owned() };
    let e = resolve(&provider, &context, &from, "lodash", false).expect_err("not declared");
    assert_eq!((e.code, e.rewrite.as_deref()), (codes::NOT_DECLARED, Some("rt add lodash")));
    assert!(e.message.contains("rt:collections"), "{}", e.message);
    let e = resolve(&provider, &context, &from, "fechas", false).expect_err("not declared");
    assert!(!e.message.contains("npm"), "{}", e.message);
}
