//! The tables that a line of text asks for, written as the Rust source of `crates/rt-cldr/src/layout_tables.rs`: where
//! a line may break (UAX #14), the direction of each code point and the brackets in pairs (UAX #9).

use crate::source::Source;
use crate::ucd::{CODE_POINTS, Lines, Rust, code_points, numbered, property, set};

/// The values of `Line_Break`. Those that [`resolved`] leaves are the names of `rt_cldr::lines::Class`.
const LINES: [&str; 49] = [
    "AL", "AI", "SG", "XX", "SA", "CJ", "AK", "AP", "AS", "B2", "BA", "BB", "BK", "CB", "CL", "CM",
    "CP", "CR", "EB", "EM", "EX", "GL", "H2", "H3", "HH", "HL", "HY", "ID", "IN", "IS", "JL", "JT",
    "JV", "LF", "NL", "NS", "NU", "OP", "PO", "PR", "QU", "RI", "SP", "SY", "VF", "VI", "WJ", "ZW",
    "ZWJ",
];
/// The values of `Bidi_Class`, which are the names of `rt_cldr::bidi::Class`, with the long names of the lines
/// `@missing`.
const DIRECTIONS: [(&str, &str); 23] = [
    ("L", "Left_To_Right"),
    ("R", "Right_To_Left"),
    ("AL", "Arabic_Letter"),
    ("ET", "European_Terminator"),
    ("AN", "Arabic_Number"),
    ("B", "Paragraph_Separator"),
    ("BN", "Boundary_Neutral"),
    ("CS", "Common_Separator"),
    ("EN", "European_Number"),
    ("ES", "European_Separator"),
    ("FSI", "First_Strong_Isolate"),
    ("LRE", "Left_To_Right_Embedding"),
    ("LRI", "Left_To_Right_Isolate"),
    ("LRO", "Left_To_Right_Override"),
    ("NSM", "Nonspacing_Mark"),
    ("ON", "Other_Neutral"),
    ("PDF", "Pop_Directional_Format"),
    ("PDI", "Pop_Directional_Isolate"),
    ("RLE", "Right_To_Left_Embedding"),
    ("RLI", "Right_To_Left_Isolate"),
    ("RLO", "Right_To_Left_Override"),
    ("S", "Segment_Separator"),
    ("WS", "White_Space"),
];
/// The general categories, with those of the quotation marks that open and close in [`INITIAL`] and [`FINAL`].
const QUOTES_AND_OTHERS: [&str; 30] = [
    "Cn", "Pi", "Pf", "Cc", "Cf", "Co", "Cs", "Ll", "Lm", "Lo", "Lt", "Lu", "Mc", "Me", "Mn", "Nd",
    "Nl", "No", "Pc", "Pd", "Pe", "Po", "Ps", "Sc", "Sk", "Sm", "So", "Zl", "Zp", "Zs",
];
const INITIAL: u8 = 1;
const FINAL: u8 = 2;
const BIDI_FILE: &str = "extracted/DerivedBidiClass.txt";
const MISSING: &str = "# @missing:";

/// The class of a code point after rule LB1, which gives one to those that need more than the file says.
fn resolved(class: &'static str, is_mark: bool) -> &'static str {
    match class {
        "AI" | "SG" | "XX" => "AL",
        "SA" if is_mark => "CM",
        "SA" => "AL",
        "CJ" => "NS",
        _ => class,
    }
}

fn line_classes(ucd: &dyn Source) -> Result<Vec<&'static str>, String> {
    let marks = set(ucd, "extracted/DerivedGeneralCategory.txt", |f| matches!(f[0], "Mn" | "Mc"))?;
    let mut classes = vec![resolved("XX", false); CODE_POINTS];
    Lines::new(ucd, "LineBreak.txt")?.each(|cps, fields| {
        let class = LINES.iter().find(|name| fields.first() == Some(name))?;
        cps.into_iter().for_each(|cp| classes[cp as usize] = resolved(class, marks[cp as usize]));
        Some(())
    })?;
    Ok(classes)
}

/// The class of each code point. Those that the file does not name have the ones of its lines `@missing`.
fn directions(ucd: &dyn Source) -> Result<Vec<&'static str>, String> {
    let mut out = vec![DIRECTIONS[0].0; CODE_POINTS];
    for (n, line) in ucd.read(BIDI_FILE)?.lines().enumerate() {
        let Some(missing) = line.strip_prefix(MISSING) else { continue };
        let read = missing.split_once(';').and_then(|(range, long)| {
            let class = DIRECTIONS.iter().find(|class| class.1 == long.trim())?;
            Some((code_points(range.trim())?, class.0))
        });
        let (range, class) =
            read.ok_or_else(|| format!("{BIDI_FILE}:{}: the line does not read", n + 1))?;
        range.into_iter().for_each(|cp| out[cp as usize] = class);
    }
    let short: Vec<&str> = DIRECTIONS.iter().map(|class| class.0).collect();
    Lines::new(ucd, BIDI_FILE)?.each(|cps, fields| {
        let class = short.iter().find(|name| fields.first() == Some(name))?;
        cps.into_iter().for_each(|cp| out[cp as usize] = class);
        Some(())
    })?;
    Ok(out)
}

/// The brackets, the other one of each pair and whether it opens.
fn brackets(ucd: &dyn Source) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    Lines::new(ucd, "BidiBrackets.txt")?.each(|cps, fields| {
        let [other, kind] = fields else { return None };
        let other = u32::from_str_radix(other, 16).ok()?;
        out.push((*cps.first()?, other, *kind == "o"));
        Some(())
    })?;
    out.sort_unstable();
    Ok(out.iter().map(|(a, b, opens)| format!("({a:#x}, {b:#x}, {opens})")).collect())
}

/// The name of a class as Rust writes the variants: `Zwj`.
fn variant(class: &str) -> String {
    let (first, rest) = class.split_at(1);
    first.to_owned() + &rest.to_ascii_lowercase()
}

/// The source of the tables.
///
/// # Errors
///
/// When a file is missing or a line does not read.
pub fn layout_tables(ucd: &dyn Source) -> Result<String, String> {
    let lines = line_classes(ucd)?;
    let directions = directions(ucd)?;
    let wide = set(ucd, "EastAsianWidth.txt", |f| matches!(f[0], "F" | "W" | "H"))?;
    let pictographic = set(ucd, "emoji/emoji-data.txt", |f| f[0] == "Extended_Pictographic")?;
    let category = "extracted/DerivedGeneralCategory.txt";
    let assigned = set(ucd, category, |f| f[0] != "Cn")?;
    let quotes = property(ucd, category, &QUOTES_AND_OTHERS)?;
    let brackets = brackets(ucd)?;
    let kinds = (0..CODE_POINTS).map(|cp| {
        let is_future_emoji = pictographic[cp] && !assigned[cp];
        (lines[cp], directions[cp], wide[cp], is_future_emoji, quotes[cp])
    });
    let mut distinct = Vec::new();
    let places = numbered(kinds, &mut distinct);
    let mut rust = Rust::default();
    rust.line("//! Tables of the Unicode Character Database 17.0.0, written by `rt-cldrgen`: do not edit.");
    rust.line("");
    rust.line("use crate::bidi::Class as Bidi;");
    rust.line("use crate::lines::{Class as Line, Kind, Quote};");
    rust.by_code_point("The place in `KINDS` of each code point", "KINDS_OF", "u8", &places);
    let kinds: Vec<String> = distinct
        .iter()
        .map(|(line, bidi, is_wide, is_future_emoji, quote)| {
            let quote = match *quote {
                INITIAL => "Opens",
                FINAL => "Closes",
                _ => "Other",
            };
            let (line, bidi) = (variant(line), variant(bidi));
            format!(
                "Kind {{ line: Line::{line}, bidi: Bidi::{bidi}, is_wide: {is_wide}, \
                 is_future_emoji: {is_future_emoji}, quote: Quote::{quote} }}"
            )
        })
        .collect();
    rust.array("What a line asks of a code point, once each.", "KINDS", "Kind", &kinds);
    rust.array(
        "The brackets that go in pairs, sorted, with the other one of the pair and whether it opens.",
        "BRACKETS",
        "(u32, u32, bool)",
        &brackets,
    );
    Ok(rust.finish())
}
