//! The breaks of lines and the bidirectional algorithm of `rt-cldr` against the conformance files of Unicode, whole.

mod support;

use std::collections::BTreeMap;

use rt_cldr::{Direction, Levels, line_breaks};
use rt_cldrgen::layout::layout_tables;
use rt_cldrgen::pinned;
use rt_cldrgen::source::{Archive, Source as _};
use support::repo;

const FILES: [&str; 6] = [
    "LineBreak.txt",
    "extracted/DerivedGeneralCategory.txt",
    "extracted/DerivedBidiClass.txt",
    "EastAsianWidth.txt",
    "emoji/emoji-data.txt",
    "BidiBrackets.txt",
];
/// The level of a character that the algorithm takes out.
const REMOVED: &str = "x";

fn ucd() -> Archive {
    pinned(&repo(), "ucd").unwrap()
}

/// The lines of a file without comments.
fn lines(name: &str) -> Vec<String> {
    let text = ucd().read(name).unwrap();
    let data = text.lines().map(|line| line.split('#').next().unwrap_or_default().trim());
    data.filter(|line| !line.is_empty()).map(str::to_owned).collect()
}

fn character(cp: &str) -> char {
    char::from_u32(u32::from_str_radix(cp, 16).unwrap()).unwrap()
}

#[test]
fn line_break_test() {
    let (mut wrong, lines) = (Vec::new(), lines("auxiliary/LineBreakTest.txt"));
    for line in &lines {
        let (mut text, mut expected) = (String::new(), Vec::new());
        for part in line.split_whitespace() {
            match part {
                "÷" => expected.push(text.len()),
                "×" => {}
                cp => text.push(character(cp)),
            }
        }
        let found: Vec<usize> = line_breaks(&text).iter().map(|place| place.at).collect();
        if found != expected {
            wrong.push(line);
        }
    }
    assert!(lines.len() > 15_000, "{}", lines.len());
    assert!(
        wrong.is_empty(),
        "{} of {}: {:#?}",
        wrong.len(),
        lines.len(),
        &wrong[..wrong.len().min(20)]
    );
}

/// The levels and the order of `text` as the files write them, or what differs from `levels` and `order`.
fn difference(
    text: &str,
    direction: Direction,
    levels: &[&str],
    order: &[usize],
) -> Option<String> {
    let count = text.chars().count();
    let paragraph = Levels::new(text, direction);
    let found = paragraph.of_line(0..count);
    let same =
        |(level, expected): (&u8, &&str)| *expected == REMOVED || level.to_string() == **expected;
    if levels.len() != count || !found.iter().zip(levels).all(same) {
        return Some(format!("{text:?} {direction:?}: {found:?}, not {levels:?}"));
    }
    let runs = paragraph.runs(0..count).into_iter().flat_map(|run| {
        let places: Vec<usize> = run.characters.collect();
        if run.is_right_to_left { places.into_iter().rev().collect() } else { places }
    });
    let found: Vec<usize> = runs.filter(|at| levels[*at] != REMOVED).collect();
    (found != order).then(|| format!("{text:?} {direction:?}: {found:?}, not {order:?}"))
}

fn numbers(field: &str) -> Vec<usize> {
    field.split_whitespace().map(|number| number.parse().unwrap()).collect()
}

fn none_is_wrong(wrong: &[String], tested: usize, at_least: usize) {
    assert!(tested > at_least, "{tested}");
    assert!(wrong.is_empty(), "{} of {tested}: {:#?}", wrong.len(), &wrong[..wrong.len().min(20)]);
}

#[test]
fn bidi_character_test() {
    let (mut wrong, lines) = (Vec::new(), lines("BidiCharacterTest.txt"));
    for line in &lines {
        let fields: Vec<&str> = line.split(';').collect();
        let text: String = fields[0].split_whitespace().map(character).collect();
        let direction = match fields[1] {
            "0" => Direction::LeftToRight,
            "1" => Direction::RightToLeft,
            _ => Direction::Auto,
        };
        if Levels::new(&text, direction).is_right_to_left() != (fields[2] == "1") {
            wrong.push(format!("{text:?} {direction:?}: the direction of the paragraph"));
        }
        let levels: Vec<&str> = fields[3].split_whitespace().collect();
        wrong.extend(difference(&text, direction, &levels, &numbers(fields[4])));
    }
    none_is_wrong(&wrong, lines.len(), 90_000);
}

#[test]
fn bidi_test() {
    // A character of each class.
    let classes: BTreeMap<&str, char> = [
        ("L", 'a'),
        ("R", '\u{5D0}'),
        ("AL", '\u{627}'),
        ("EN", '1'),
        ("ES", '+'),
        ("ET", '%'),
        ("AN", '\u{661}'),
        ("CS", ','),
        ("NSM", '\u{300}'),
        ("BN", '\u{AD}'),
        ("B", '\u{2029}'),
        ("S", '\t'),
        ("WS", ' '),
        ("ON", '!'),
        ("LRE", '\u{202A}'),
        ("RLE", '\u{202B}'),
        ("PDF", '\u{202C}'),
        ("LRO", '\u{202D}'),
        ("RLO", '\u{202E}'),
        ("LRI", '\u{2066}'),
        ("RLI", '\u{2067}'),
        ("FSI", '\u{2068}'),
        ("PDI", '\u{2069}'),
    ]
    .into();
    let directions = [Direction::Auto, Direction::LeftToRight, Direction::RightToLeft];
    let (mut wrong, mut tested) = (Vec::new(), 0);
    let (mut levels, mut order) = (String::new(), Vec::new());
    for line in lines("BidiTest.txt") {
        if let Some(given) = line.strip_prefix("@Levels:") {
            given.trim().clone_into(&mut levels);
            continue;
        }
        if let Some(given) = line.strip_prefix("@Reorder:") {
            order = numbers(given);
            continue;
        }
        let (input, which) = line.split_once(';').unwrap();
        let text: String = input.split_whitespace().map(|class| classes[class]).collect();
        let which: u8 = which.trim().parse().unwrap();
        let levels: Vec<&str> = levels.split_whitespace().collect();
        for (_, direction) in
            directions.into_iter().enumerate().filter(|(n, _)| which & (1 << n) != 0)
        {
            tested += 1;
            wrong.extend(difference(&text, direction, &levels, &order));
        }
    }
    none_is_wrong(&wrong, tested, 700_000);
}

#[test]
fn a_line_that_does_not_read_is_an_error() {
    let all = ucd();
    let good: BTreeMap<String, String> =
        FILES.iter().map(|name| ((*name).to_owned(), all.read(name).unwrap())).collect();
    assert!(layout_tables(&good).is_ok());
    for name in FILES {
        let mut bad = good.clone();
        bad.insert(name.to_owned(), "# nothing\n110000; ?\n".to_owned());
        assert_eq!(layout_tables(&bad).unwrap_err(), format!("{name}:2: the line does not read"));
        bad.remove(name);
        assert_eq!(layout_tables(&bad).unwrap_err(), format!("no file {name}"));
    }
    let mut bad = good.clone();
    bad.insert(FILES[2].to_owned(), "# @missing: 0000..10FFFF; Sideways\n".to_owned());
    assert_eq!(layout_tables(&bad).unwrap_err(), format!("{}:1: the line does not read", FILES[2]));
}
