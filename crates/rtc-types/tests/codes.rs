//! The table of type codes equals the contract `contracts/type-codes.md` of 007 (FR-005).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rtc_types::codes::{
    CODES, JSX, NO_OVERLOAD, NOT_ASSIGNABLE, NOT_HASHABLE, OPTION_UNDEFINED, OTHER, STRICT, STRICT_OFFICIAL,
    TOO_COMPLEX, for_official,
};
use rtc_types::{File, check};

#[test]
fn the_codes_are_the_rows_of_the_contract() {
    let contract = include_str!("../../../specs/007-type-checker/contracts/type-codes.md");
    let rows: Vec<(String, String, String)> = contract
        .lines()
        .filter_map(|line| line.strip_prefix("| `type::"))
        .map(|rest| {
            let cells: Vec<&str> = rest.split(" | ").collect();
            let name = format!("type::{}", cells[0].trim_end_matches('`'));
            (name, cells[1].to_owned(), cells[2].trim_end_matches(" |").to_owned())
        })
        .collect();
    assert_eq!(rows.len(), CODES.len());
    for ((name, numbers, meaning), code) in rows.iter().zip(CODES) {
        assert_eq!(name, code.name);
        assert_eq!(meaning, code.meaning);
        let listed: Vec<String> = code.official.iter().map(u32::to_string).collect();
        let expected = match code.name {
            OTHER => "any other".to_owned(),
            NOT_HASHABLE | OPTION_UNDEFINED => "none".to_owned(),
            _ => listed.join(", "),
        };
        assert_eq!(numbers, &expected, "{name}");
    }
}

#[test]
fn an_official_number_maps_to_the_first_code_that_lists_it() {
    assert_eq!(for_official(2322), NOT_ASSIGNABLE);
    assert_eq!(for_official(2769), NO_OVERLOAD);
    assert_eq!(for_official(9999), OTHER);
}

/// The codes of a program, with the number each diagnostic carries.
fn reported(name: &str, text: &str) -> Vec<(&'static str, u32)> {
    check(&[File { name, text }]).diagnostics.iter().map(|d| (d.code, d.official)).collect()
}

#[test]
fn an_error_given_by_its_number_has_the_code_that_lists_it() {
    let digits = "type D = \"0\" | \"1\" | \"2\" | \"3\" | \"4\" | \"5\" | \"6\" | \"7\" | \"8\" | \"9\";\n";
    let wide = format!("{digits}type Code = `${{D}}${{D}}${{D}}${{D}}${{D}}${{D}}`;\nexport type {{ Code }};\n");
    assert_eq!(reported("main.ts", &wide), [(TOO_COMPLEX, 2590)]);
    let tag = "declare namespace JSX { interface Element { a: 1 } }\nconst Tag = 1;\nexport const t = <Tag />;\n";
    assert_eq!(reported("main.tsx", tag), [(JSX, 2604)]);
    let props = "declare namespace JSX { interface Element { a: 1 } }\ninterface P { a: number; b?: number }\n\
        declare const p: P;\ndeclare function Tag(props: P): JSX.Element;\n";
    let replaced = format!("{props}export const t = <Tag a={{1}} b={{2}} {{...p}} />;\n");
    assert_eq!(reported("main.tsx", &replaced), [(OTHER, 2783)]);
    let derived = "class A {}\nexport class B extends A {\n  constructor() {}\n}\n";
    assert_eq!(reported("main.ts", derived), [(OTHER, 2377)]);
}

/// The Rust files of the folder `folder` and of those in it.
fn sources_of(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).expect("the sources").map(|entry| entry.expect("a source").path());
    let (folders, files): (Vec<_>, Vec<_>) = entries.partition(|path| path.is_dir());
    let files = files.into_iter().filter(|path| path.extension().is_some_and(|extension| extension == "rs"));
    files.chain(folders.iter().flat_map(|folder| sources_of(folder))).collect()
}

#[test]
fn a_number_of_two_codes_is_reported_with_the_code_chosen_by_the_check() {
    let numbers = CODES.iter().flat_map(|code| code.official);
    let shared: BTreeSet<u32> =
        numbers.copied().filter(|n| CODES.iter().filter(|code| code.official.contains(n)).count() > 1).collect();
    // `report_official` would take the first code of these numbers, so no check gives it one of them.
    assert_eq!(shared, BTreeSet::from([2769, 18050]));
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for path in sources_of(&sources) {
        let text = std::fs::read_to_string(&path).expect("a source");
        for number in &shared {
            assert!(!text.contains(&format!("report_official({number}")), "TS{number} in {}", path.display());
        }
    }
}

#[test]
fn the_strict_codes_are_those_of_the_rules_of_003() {
    let contract = include_str!("../../../specs/003-strict-language/contracts/strict-rules.md");
    let mut named: Vec<&str> = contract
        .match_indices("`strict::")
        .map(|(at, _)| {
            let rest = &contract[at + 1..];
            &rest[..rest.find('`').expect("a closing quote")]
        })
        .collect();
    named.sort_unstable();
    named.dedup();
    assert_eq!(named, STRICT);
    assert!(STRICT_OFFICIAL.iter().all(|(code, _)| STRICT.contains(code)));
}
