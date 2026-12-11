//! Every code `rtc-syntax` gives is in the table of `contracts/syntax-codes.md` of 006 (FR-003).

use rtc_syntax::codes::ALL;

#[test]
fn every_code_is_in_the_contract() {
    let contract = include_str!("../../../specs/006-parser-and-modules/contracts/syntax-codes.md");
    for code in ALL {
        assert!(contract.contains(&format!("| `{code}` |")), "{code} is not in the contract");
    }
    let listed = contract.lines().filter(|l| l.starts_with("| `syntax::")).count();
    assert_eq!(listed, ALL.len(), "the contract and the codes have the same entries");
}
