//! The secret of the tables of a program that a build runs (015 FR-006). It is of the process, so this test is alone.

use rt_abi::hash_entry::{KNOWN_SECRET, OWN_SECRET, rt_hash_secret, use_known_secret};

#[test]
fn a_program_that_a_build_runs_makes_its_tables_with_the_known_secret() {
    assert_eq!(rt_hash_secret(), OWN_SECRET);
    use_known_secret();
    assert_eq!(rt_hash_secret(), KNOWN_SECRET);
}
