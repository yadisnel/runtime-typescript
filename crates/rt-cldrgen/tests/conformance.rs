//! Conformance of the CLDR root collation with the two test files of the pinned CLDR release. They list strings in
//! ascending order: every key is at most the next one's, compared at the identical level so that equal keys are ordered
//! by code point.

mod support;

use rt_cldrgen::pinned;
use rt_cldrgen::source::{Archive, Source as _};
use rt_collation::{Alternate, Collation, Collations, Strength};

/// Checks that the lines of `name` come in ascending order; returns how many were compared.
fn in_order(cldr: &Archive, name: &str, alternate: Alternate) -> usize {
    let all = Collations::from_bytes(rt_cldr::COLLATION_ROOT, rt_cldr::COLLATION_LOCALES).unwrap();
    // As ICU's conformance test: with canonical reordering.
    let c = Collation {
        strength: Strength::Identical,
        alternate,
        normalization: true,
        ..Collation::default()
    };
    let mut previous: Option<(Vec<u8>, String)> = None;
    let mut lines = 0;
    for line in cldr.read(&format!("common/uca/{name}")).unwrap().lines() {
        // `0338 0334;\t# (…) COMBINING …`: the code points come before the `;`.
        let line = line.split(['#', ';']).next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let cps: Vec<u32> =
            line.split_whitespace().map(|h| u32::from_str_radix(h, 16).expect("hex")).collect();
        let key = all.sort_key_code_points(&c, &cps);
        if let Some((prev, prev_line)) = &previous {
            assert!(prev <= &key, "{name}: «{prev_line}» sorts after «{line}»");
        }
        previous = Some((key, line.to_owned()));
        lines += 1;
    }
    lines
}

#[test]
fn the_cldr_root_collation() {
    let cldr = pinned(&support::repo(), "cldr-common").unwrap();
    assert_eq!(
        in_order(&cldr, "CollationTest_CLDR_NON_IGNORABLE_SHORT.txt", Alternate::NonIgnorable),
        206_298
    );
    assert_eq!(
        in_order(&cldr, "CollationTest_CLDR_SHIFTED_SHORT.txt", Alternate::Shifted),
        227_809
    );
}
