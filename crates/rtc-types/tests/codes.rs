//! The table of type codes equals the contract `contracts/type-codes.md` of 007 (FR-005).

use rtc_types::codes::{CODES, NO_OVERLOAD, NOT_ASSIGNABLE, OTHER, STRICT, STRICT_OFFICIAL, for_official};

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
        let expected = if listed.is_empty() { "any other".to_owned() } else { listed.join(", ") };
        assert_eq!(numbers, &expected, "{name}");
    }
}

#[test]
fn an_official_number_maps_to_the_first_code_that_lists_it() {
    assert_eq!(for_official(2322), NOT_ASSIGNABLE);
    assert_eq!(for_official(2769), NO_OVERLOAD);
    assert_eq!(for_official(9999), OTHER);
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
