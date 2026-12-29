//! The names of the library of TypeScript (007 FR-008): each one of `data/lib-names.txt` has a type in rt, or a program
//! that names it gets an error. None reads as the error type in silence, which any use would fit.

use std::collections::BTreeSet;

use rtc_syntax::source_map::LineIndex;
use rtc_types::{File, check};

/// The names of the library: the types, a line `====` and the values.
const NAMES: &str = include_str!("../data/lib-names.txt");

/// The names of the types, or those of the values.
fn names(values: bool) -> Vec<&'static str> {
    let (types, after) = NAMES.split_once("====\n").expect("the two lists");
    let list = if values { after } else { types };
    list.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).collect()
}

/// A class that nothing but its instances fits.
const PROBE: &str = "class Probe {\n  #mark = 1;\n  get mark(): number {\n    return this.#mark;\n  }\n}\n";

/// The names among `names` that no line of the program `line` makes of each one gets a diagnostic for.
fn silent(names: &[&str], line: impl Fn(usize, &str) -> String) -> Vec<String> {
    let lines: Vec<String> = names.iter().enumerate().map(|(i, name)| line(i, name)).collect();
    let text = format!("{PROBE}{}\n", lines.join("\n"));
    let index = LineIndex::new(&text);
    let reported: BTreeSet<u32> = check(&[File { name: "main.ts", text: &text }])
        .diagnostics
        .iter()
        .map(|d| index.position(d.start).line)
        .collect();
    let first = u32::try_from(PROBE.lines().count()).expect("a short text") + 1;
    let unreported = |i: &usize| !reported.contains(&(first + u32::try_from(*i).expect("fewer lines than u32::MAX")));
    (0..names.len()).filter(unreported).map(|i| names[i].to_owned()).collect()
}

#[test]
fn every_type_of_the_library_is_known_or_rejected() {
    let line = |i: usize, name: &str| format!("export const t{i} = (value: {name}): Probe => value;");
    assert_eq!(silent(&names(false), line), Vec::<String>::new());
}

#[test]
fn a_message_does_not_show_the_name_that_a_web_standard_gives_to_a_type() {
    // `std/web/crypto_key.ts` declares an interface with the members of `algorithm`.
    let text = "export const key = (algorithm: { name: string }): Promise<CryptoKey | CryptoKeyPair> =>\n  \
        crypto.subtle.generateKey(algorithm, true, []);\n\
        export const wrong = (algorithm: { name: string }): number => algorithm;\n";
    let found: Vec<String> =
        check(&[File { name: "main.ts", text }]).diagnostics.into_iter().map(|found| found.message).collect();
    assert_eq!(found, ["Type '{ name: string; }' is not assignable to type 'number'."]);
}

#[test]
fn every_value_of_the_library_is_known_or_rejected() {
    let line = |i: usize, name: &str| format!("export const v{i}: Probe = {name};");
    assert_eq!(silent(&names(true), line), Vec::<String>::new());
}
