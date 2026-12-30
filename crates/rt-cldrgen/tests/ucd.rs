//! The algorithms of `rt-cldr` against the conformance files of the Unicode Character Database, whole.

mod support;

use std::collections::{BTreeMap, BTreeSet};

use rt_cldr::case::{self, Language};
use rt_cldr::{Form, Granularity, breaks, is_normalized, normalize};
use rt_cldrgen::scripts::script_tables;
use rt_cldrgen::source::{Archive, Source as _};
use rt_cldrgen::ucd::tables;
use rt_cldrgen::{pinned, pinned_file};
use rt_std_web::idna::{to_ascii, to_unicode};
use support::repo;

fn ucd() -> Archive {
    pinned(&repo(), "ucd").unwrap()
}

fn cps(field: &str) -> Vec<u32> {
    field.split_whitespace().map(|cp| u32::from_str_radix(cp, 16).unwrap()).collect()
}

/// The lines of a file without comments, split at `;`.
fn lines(name: &str) -> Vec<Vec<String>> {
    let text = ucd().read(name).unwrap();
    let data = text.lines().map(|line| line.split('#').next().unwrap_or_default().trim());
    data.filter(|line| !line.is_empty())
        .map(|line| line.split(';').map(|field| field.trim().to_owned()).collect())
        .collect()
}

fn form(form: Form, text: &[u32]) -> Vec<u32> {
    normalize(form, text.iter().copied()).collect()
}

#[test]
fn normalization_test() {
    let (mut tested, mut part_one, mut single) = (0, false, BTreeSet::new());
    for line in lines("NormalizationTest.txt") {
        if line[0].starts_with('@') {
            part_one = line[0] == "@Part1";
            continue;
        }
        let c: Vec<Vec<u32>> = line[..5].iter().map(|field| cps(field)).collect();
        if part_one {
            single.insert(c[0][0]);
        }
        for (n, text) in c.iter().enumerate() {
            let canonical = if n < 3 { (&c[1], &c[2]) } else { (&c[3], &c[4]) };
            let expected = [
                (Form::Nfc, canonical.0),
                (Form::Nfd, canonical.1),
                (Form::Nfkc, &c[3]),
                (Form::Nfkd, &c[4]),
            ];
            for (to, expected) in expected {
                assert_eq!(form(to, text), *expected, "{to:?} of {text:x?}");
                let same = text == expected;
                assert_eq!(is_normalized(to, text.iter().copied()), same, "{to:?} of {text:x?}");
            }
        }
        tested += 1;
    }
    assert!(tested > 19_000, "{tested} lines");
    for cp in (0..0x11_0000).filter(|cp| !single.contains(cp)) {
        for to in [Form::Nfc, Form::Nfd, Form::Nfkc, Form::Nfkd] {
            assert!(normalize(to, [cp].into_iter()).eq([cp]), "{to:?} of {cp:x}");
        }
    }
}

fn break_test(granularity: Granularity, name: &str, at_least: usize) {
    let mut tested = 0;
    for line in lines(name) {
        let (mut text, mut expected) = (Vec::new(), Vec::new());
        for part in line[0].split_whitespace().skip(1) {
            match part {
                "÷" => expected.push(text.len()),
                "×" => {}
                cp => text.extend(cps(cp)),
            }
        }
        let places = text.iter().copied().enumerate();
        let found: Vec<usize> = breaks(granularity, places, text.len()).collect();
        assert_eq!(found, expected, "{text:x?}");
        tested += 1;
    }
    assert!(tested >= at_least, "{name}: {tested} lines");
}

#[test]
fn grapheme_break_test() {
    break_test(Granularity::Grapheme, "auxiliary/GraphemeBreakTest.txt", 700);
}

#[test]
fn word_break_test() {
    break_test(Granularity::Word, "auxiliary/WordBreakTest.txt", 1_900);
}

#[test]
fn sentence_break_test() {
    break_test(Granularity::Sentence, "auxiliary/SentenceBreakTest.txt", 500);
}

/// Lower, title and upper case of every code point: `UnicodeData.txt`, and `SpecialCasing.txt` over it.
#[test]
fn case_of_every_code_point() {
    let mut expected: BTreeMap<u32, [Vec<u32>; 3]> = BTreeMap::new();
    for line in lines("UnicodeData.txt") {
        let cp = cps(&line[0])[0];
        let to = |field: &str| if field.is_empty() { vec![cp] } else { cps(field) };
        expected.insert(cp, [to(&line[13]), to(&line[14]), to(&line[12])]);
    }
    for line in lines("SpecialCasing.txt").iter().filter(|line| line[4].is_empty()) {
        expected.insert(cps(&line[0])[0], [cps(&line[1]), cps(&line[2]), cps(&line[3])]);
    }
    for (cp, [lower, title, upper]) in expected {
        assert_eq!(case::lower(Language::Root, &[cp]), lower, "lower case of {cp:x}");
        assert_eq!(case::title(Language::Root, &[cp]), title, "title case of {cp:x}");
        assert_eq!(case::upper(Language::Root, &[cp]), upper, "upper case of {cp:x}");
    }
}

#[test]
fn case_folding() {
    let mut expected: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for line in lines("CaseFolding.txt").iter().filter(|line| matches!(&*line[1], "C" | "F")) {
        expected.insert(cps(&line[0])[0], cps(&line[2]));
    }
    for cp in 0..0x11_0000 {
        let folded: Vec<u32> = case::fold([cp].into_iter()).collect();
        assert_eq!(folded, expected.remove(&cp).unwrap_or(vec![cp]), "folding of {cp:x}");
    }
}

#[test]
fn a_line_that_does_not_read_is_an_error() {
    let all = ucd();
    let names = [
        "auxiliary/GraphemeBreakProperty.txt",
        "auxiliary/WordBreakProperty.txt",
        "auxiliary/SentenceBreakProperty.txt",
        "emoji/emoji-data.txt",
        "EastAsianWidth.txt",
        "extracted/DerivedGeneralCategory.txt",
        "DerivedCoreProperties.txt",
        "PropList.txt",
        "UnicodeData.txt",
        "DerivedNormalizationProps.txt",
        "SpecialCasing.txt",
        "CaseFolding.txt",
    ];
    each_is_read(&all, &names, "110000; ?", |files| tables(files));
    let names = ["extracted/DerivedGeneralCategory.txt", "Scripts.txt", "BidiMirroring.txt"];
    let mut with_codes = BTreeMap::new();
    with_codes.insert("PropertyValueAliases.txt", all.read("PropertyValueAliases.txt").unwrap());
    each_is_read(&all, &names, "110000; ?", |files| {
        let codes = with_codes.iter().map(|(name, text)| ((*name).to_owned(), text.clone()));
        script_tables(&files.clone().into_iter().chain(codes).collect::<BTreeMap<_, _>>())
    });
    let mut files: BTreeMap<String, String> =
        names.iter().map(|name| ((*name).to_owned(), all.read(name).unwrap())).collect();
    assert_eq!(script_tables(&files).unwrap_err(), "no file PropertyValueAliases.txt");
    files.insert(
        "PropertyValueAliases.txt".to_owned(),
        "gc; Cn ; Unassigned\nsc ; Arab\n".to_owned(),
    );
    let error = script_tables(&files).unwrap_err();
    assert_eq!(error, "PropertyValueAliases.txt:2: the line does not read");
}

/// `write` reads all of `names`: without one, or with `wrong` as a line of it, it says which one.
fn each_is_read(
    all: &Archive,
    names: &[&str],
    wrong: &str,
    write: impl Fn(&BTreeMap<String, String>) -> Result<String, String>,
) {
    let good: BTreeMap<String, String> =
        names.iter().map(|name| ((*name).to_owned(), all.read(name).unwrap())).collect();
    assert!(write(&good).is_ok());
    for name in names {
        let mut bad = good.clone();
        bad.insert((*name).to_owned(), format!("# nothing\n{wrong}\n"));
        assert_eq!(write(&bad).unwrap_err(), format!("{name}:2: the line does not read"));
        bad.remove(*name);
        assert_eq!(write(&bad).unwrap_err(), format!("no file {name}"));
    }
}

/// The script, the general category and the mirrored one of every character, against the files.
#[test]
fn scripts_categories_and_mirrors() {
    let range = |field: &str| match field.split_once("..") {
        Some((first, last)) => cps(first)[0]..=cps(last)[0],
        None => cps(field)[0]..=cps(field)[0],
    };
    let mut codes = BTreeMap::new();
    for line in lines("PropertyValueAliases.txt").iter().filter(|line| line[0] == "sc") {
        codes.insert(line[2].clone(), line[1].clone());
    }
    let mut scripts: BTreeMap<u32, String> = BTreeMap::new();
    for line in lines("Scripts.txt") {
        range(&line[0]).for_each(|cp| drop(scripts.insert(cp, codes[&line[1]].clone())));
    }
    let mut categories: BTreeMap<u32, String> = BTreeMap::new();
    for line in lines("extracted/DerivedGeneralCategory.txt") {
        range(&line[0]).for_each(|cp| drop(categories.insert(cp, line[1].clone())));
    }
    let mirrors: BTreeMap<u32, u32> = lines("BidiMirroring.txt")
        .iter()
        .map(|line| (cps(&line[0])[0], cps(&line[1])[0]))
        .collect();
    for c in '\0'..=char::MAX {
        let cp = u32::from(c);
        let script = scripts.get(&cp).map_or("Zzzz", String::as_str);
        assert_eq!(rt_cldr::script(c), script.as_bytes(), "script of {cp:x}");
        assert_eq!(format!("{:?}", rt_cldr::category(c)), categories[&cp], "category of {cp:x}");
        assert_eq!(
            rt_cldr::mirrored(c).map(u32::from),
            mirrors.get(&cp).copied(),
            "mirror of {cp:x}"
        );
    }
}

/// A field of `IdnaTestV2.txt`, whose escapes are code points; nothing for one with a lone surrogate.
fn unescaped(field: &str) -> Option<String> {
    let mut units = Vec::new();
    let mut rest = field;
    while let Some(at) = rest.find('\\') {
        units.extend(rest[..at].encode_utf16());
        let (digits, after) = match rest[at + 1..].strip_prefix("x{") {
            Some(braced) => braced.split_once('}').unwrap(),
            None => rest[at + 2..].split_at(4),
        };
        match char::from_u32(u32::from_str_radix(digits, 16).unwrap()) {
            Some(c) => units.extend(c.encode_utf16(&mut [0; 2]).iter()),
            None => units.push(u16::from_str_radix(digits, 16).unwrap()),
        }
        rest = after;
    }
    units.extend(rest.encode_utf16());
    String::from_utf16(&units).ok()
}

/// Whether a status has an error of the checks that a URL asks for: not those of lengths (`A4_1`, `A4_2`, and
/// `X4_2` for an empty label), of hyphens (`V2`, `V3`) nor of the characters of STD3 (`U1`).
fn is_wrong(status: &str) -> bool {
    let errors = status.trim_matches(['[', ']']).split(',').map(str::trim);
    errors
        .filter(|e| !e.is_empty())
        .any(|e| !matches!(e, "A4_1" | "A4_2" | "X4_2" | "V2" | "V3" | "U1"))
}

#[test]
fn domain_names() {
    let file = pinned_file(&repo(), "idna-test").unwrap();
    let mut tested = 0;
    for line in file["IdnaTestV2.txt"].lines() {
        let data = line.split('#').next().unwrap_or_default();
        if data.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = data.split(';').map(str::trim).collect();
        let text =
            |field: &str| if field == "\"\"" { Some(String::new()) } else { unescaped(field) };
        let or = |field: usize, other: Option<String>| match fields[field] {
            "" => other,
            field => text(field),
        };
        let Some(source) = text(fields[0]) else { continue };
        let Some(unicode) = or(1, Some(source.clone())) else { continue };
        let is_unicode_wrong = is_wrong(fields[2]);
        let (given, is_right) = to_unicode(&source);
        assert_eq!(is_right, !is_unicode_wrong, "{line}");
        if is_right {
            assert_eq!(given, unicode, "{line}");
        }
        let status = if fields[4].is_empty() { fields[2] } else { fields[4] };
        let ascii = or(3, Some(unicode)).filter(|_| !is_wrong(status));
        assert_eq!(to_ascii(&source), ascii, "{line}");
        tested += 1;
    }
    assert!(tested > 6000, "{tested} lines");
}
