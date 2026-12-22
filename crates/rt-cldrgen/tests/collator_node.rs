//! Every collation of `rt-cldr` against `Intl.Collator` of the reference engine: random strings of many scripts and of
//! the strings each tailoring moves, sorted by rt and compared in pairs by both. The pinned Node.js runs on Linux only.

#![cfg(target_os = "linux")]

mod support;

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::Command;

use rt_cldr::{COLLATION_LOCALES, COLLATION_ROOT};
use rt_collation::{Alternate, Collation, Collations, LocaleTables};

/// The strings of a collation that is the root's, and of one with its own rules.
const STRINGS: (usize, usize) = (60, 400);

/// Characters of many scripts, marks in and out of order, digits, punctuation, ideographs and a merge separator.
const COMMON: &str = "aAbBcCdDhHlLnNoOsSzZyYëéèêñöøåæßıiIſ·ʔ '-_.,$€1293٣०\u{301}\u{308}\u{327}\u{323}\u{30c}абгеёийяІΑάασςאבגשׁعبةیکहिंकदไเกาかがカｶガーヽ一丁万三人中漢字㐀𠀀丬乡가각한가★😀\u{200d}\u{fffe}Ღა";

/// The reference engine's side: a line per collation, its ID and the strings in rt's order, each after `<`, or `=` when
/// rt says that it equals the one before. Prints the pairs it orders in another way.
const SCRIPT: &str = r#"
const types = { dictionary: "dict", gb2312han: "gb2312", phonebook: "phonebk", traditional: "trad" };
for (const line of require("node:fs").readFileSync(process.argv[2], "utf8").trim().split("\n")) {
  const [id, ...strings] = line.split("\t");
  const [locale, type] = id.split("@collation=");
  const tag = locale === "en_US_POSIX" ? "en-US-u-va-posix" : locale.replaceAll("_", "-");
  const collator = type === "search"
    ? new Intl.Collator(tag, { usage: "search" })
    : new Intl.Collator(new Intl.Locale(tag, type ? { collation: types[type] ?? type } : {}));
  const text = (s) => String.fromCharCode(...s.slice(1).match(/.{4}/g).map((unit) => parseInt(unit, 16)));
  for (let i = 1; i < strings.length; i++) {
    const [a, b] = [text(strings[i - 1]), text(strings[i])];
    const order = collator.compare(a, b);
    if (strings[i][0] === "=" ? order !== 0 : order >= 0) {
      console.log(id, strings[i - 1].slice(1), strings[i], order);
    }
  }
}
console.log("done");
"#;

/// The next of a xorshift sequence, below `n`.
fn below(state: &mut u64, n: usize) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    usize::try_from(*state % n as u64).expect("below n")
}

/// The strings a tailoring maps, with their contexts.
fn tailored(tables: &LocaleTables, all: &Collations, id: &str) -> Vec<String> {
    let opened = all.model().resolve(id);
    let of =
        tables.tailorings.iter().find(|(b, ty, _)| (b, ty) == (&opened.locale, &opened.collation));
    let mappings = of.map(|(_, _, t)| t.mappings.as_slice()).unwrap_or_default();
    mappings
        .iter()
        .filter_map(|(b, s, _)| b.iter().chain(s).map(|c| char::from_u32(*c)).collect())
        .collect()
}

/// Whether ICU compares the pair without its common prefix and forgets that the prefix ends in ignored punctuation: a
/// Thai sign of class 0 after it counts there. The sort keys of ICU ignore the sign, as UTS #10 says and rt does.
fn loses_the_punctuation(collation: &Collation, a: &str, b: &str) -> bool {
    let signs = ['\u{e3a}', '\u{e47}', '\u{e4c}', '\u{e4d}', '\u{e4e}'];
    let common = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let next = [a, b].iter().any(|s| s.chars().nth(common).is_some_and(|c| signs.contains(&c)));
    collation.alternate == Alternate::Shifted && next
}

#[test]
fn every_collation_orders_as_the_reference_engine() {
    let node = match std::env::var_os("RT_NODE") {
        Some(node) => PathBuf::from(node),
        None => xtask::strict_suite::pinned_node(&support::repo()).expect("the pinned Node.js"),
    };
    let all = Collations::from_bytes(COLLATION_ROOT, COLLATION_LOCALES).unwrap();
    let tables = LocaleTables::from_bytes(COLLATION_LOCALES).unwrap();
    let common: Vec<char> = COMMON.chars().collect();
    let (mut state, mut input) = (0x9E37_79B9_7F4A_7C15, String::new());
    // ECMA-402 does not let a program ask for the type `standard`.
    for id in all.model().accepted().into_iter().filter(|id| !id.ends_with("=standard")) {
        let collation = Collation { normalization: true, ..all.collation(&id) };
        let special = tailored(&tables, &all, &id);
        let count = if special.is_empty() { STRINGS.0 } else { STRINGS.1 };
        let mut strings: Vec<(Vec<u8>, String)> = (0..count)
            .map(|_| {
                let mut s = String::new();
                for _ in 0..=below(&mut state, 4) {
                    if !special.is_empty() && below(&mut state, 2) == 0 {
                        s.push_str(&special[below(&mut state, special.len())]);
                    } else {
                        s.push(common[below(&mut state, common.len())]);
                    }
                }
                (all.sort_key(&collation, &s), s)
            })
            .collect();
        strings.sort();
        strings.dedup_by(|b, a| loses_the_punctuation(&collation, &a.1, &b.1));
        input.push_str(&id);
        let mut last: &[u8] = &[];
        for (key, s) in &strings {
            input.push_str(if key == last { "\t=" } else { "\t<" });
            s.encode_utf16().for_each(|unit| write!(input, "{unit:04x}").unwrap());
            last = key;
        }
        input.push('\n');
    }
    let dir = std::env::temp_dir().join(format!("rt-collator-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("strings.txt"), input).unwrap();
    std::fs::write(dir.join("compare.cjs"), SCRIPT).unwrap();
    let out =
        Command::new(node).current_dir(&dir).args(["compare.cjs", "strings.txt"]).output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "done\n");
}
