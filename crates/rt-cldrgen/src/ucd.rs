//! The tables of the Unicode Character Database, written as the Rust source of `crates/rt-cldr/src/tables.rs`: the
//! properties that break text and measure it, normalization, and the case mappings that the standard library of Rust
//! does not have.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::source::Source;

/// How many code points there are.
pub(crate) const CODE_POINTS: usize = 0x11_0000;
/// The code points of a block of a table by code point, as a power of two.
const BLOCK: usize = 6;

/// The values of `Grapheme_Cluster_Break`, in the order of `rt_cldr::segment`.
const GRAPHEME: [&str; 14] = [
    "Other",
    "CR",
    "LF",
    "Control",
    "Extend",
    "ZWJ",
    "Regional_Indicator",
    "Prepend",
    "SpacingMark",
    "L",
    "V",
    "T",
    "LV",
    "LVT",
];
/// The values of `Indic_Conjunct_Break`.
const CONJUNCT: [&str; 4] = ["None", "Consonant", "Linker", "Extend"];
/// The values of `Word_Break`.
const WORD: [&str; 19] = [
    "Other",
    "CR",
    "LF",
    "Newline",
    "Extend",
    "ZWJ",
    "Format",
    "Regional_Indicator",
    "Katakana",
    "Hebrew_Letter",
    "ALetter",
    "Single_Quote",
    "Double_Quote",
    "MidNumLet",
    "MidLetter",
    "MidNum",
    "Numeric",
    "ExtendNumLet",
    "WSegSpace",
];
/// The values of `Sentence_Break`.
const SENTENCE: [&str; 15] = [
    "Other",
    "CR",
    "LF",
    "Sep",
    "Extend",
    "Format",
    "Sp",
    "Lower",
    "Upper",
    "OLetter",
    "Numeric",
    "ATerm",
    "SContinue",
    "STerm",
    "Close",
];

/// A file read line by line: the fields between `;` without comments, and the errors with their place.
pub(crate) struct Lines<'a> {
    name: &'a str,
    text: String,
}

impl<'a> Lines<'a> {
    pub(crate) fn new(source: &dyn Source, name: &'a str) -> Result<Lines<'a>, String> {
        Ok(Lines { name, text: source.read(name)? })
    }

    /// Calls `take` with the code points of the first field and the other fields of each line.
    pub(crate) fn each(
        &self,
        mut take: impl FnMut(Vec<u32>, &[&str]) -> Option<()>,
    ) -> Result<(), String> {
        for (n, line) in self.text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split(';').map(str::trim).collect();
            let taken = code_points(fields[0]).and_then(|cps| take(cps, &fields[1..]));
            taken.ok_or_else(|| format!("{}:{}: the line does not read", self.name, n + 1))?;
        }
        Ok(())
    }
}

/// The code points of `0041`, `0041..005A` or `0041 0300`.
pub(crate) fn code_points(field: &str) -> Option<Vec<u32>> {
    let one = |s: &str| u32::from_str_radix(s, 16).ok().filter(|cp| (*cp as usize) < CODE_POINTS);
    match field.split_once("..") {
        Some((lo, hi)) => Some((one(lo)?..=one(hi)?).collect()),
        None => field.split_whitespace().map(one).collect(),
    }
}

/// The value in `names` of each code point that the file gives one.
pub(crate) fn property(source: &dyn Source, file: &str, names: &[&str]) -> Result<Vec<u8>, String> {
    let mut out = vec![0; CODE_POINTS];
    Lines::new(source, file)?.each(|cps, fields| {
        let value = u8::try_from(names.iter().position(|name| *name == fields[0])?).ok()?;
        cps.into_iter().for_each(|cp| out[cp as usize] = value);
        Some(())
    })?;
    Ok(out)
}

/// The code points of the lines whose fields `is` accepts.
pub(crate) fn set(
    source: &dyn Source,
    file: &str,
    is: impl Fn(&[&str]) -> bool,
) -> Result<Vec<bool>, String> {
    let mut out = vec![false; CODE_POINTS];
    Lines::new(source, file)?.each(|cps, fields| {
        if is(fields) {
            cps.into_iter().for_each(|cp| out[cp as usize] = true);
        }
        Some(())
    })?;
    Ok(out)
}

/// The Rust source being written.
#[derive(Default)]
pub(crate) struct Rust(String);

impl Rust {
    /// What was written.
    pub(crate) fn finish(self) -> String {
        self.0
    }

    pub(crate) fn line(&mut self, text: &str) {
        self.0.push_str(text);
        self.0.push('\n');
    }

    /// A static array of `values`, already written as Rust.
    pub(crate) fn array(&mut self, doc: &str, name: &str, ty: &str, values: &[String]) {
        let _ = write!(
            self.0,
            "\n/// {doc}\n#[rustfmt::skip]\npub(crate) static {name}: [{ty}; {}] = [",
            values.len()
        );
        let mut width = usize::MAX;
        for value in values {
            if width.saturating_add(value.len() + 2) > 118 {
                self.0.push_str("\n   ");
                width = 3;
            }
            let _ = write!(self.0, " {value},");
            width += value.len() + 2;
        }
        self.line("\n];");
    }

    /// A table by code point in two steps: the block of each group of 64 code points, and the blocks.
    pub(crate) fn by_code_point(&mut self, doc: &str, name: &str, ty: &str, values: &[usize]) {
        let mut blocks: BTreeMap<&[usize], usize> = BTreeMap::new();
        let (mut index, mut data) = (Vec::new(), Vec::new());
        for block in values.chunks(1 << BLOCK) {
            let next = blocks.len();
            let at = *blocks.entry(block).or_insert_with(|| {
                data.extend(block.iter().map(ToString::to_string));
                next
            });
            index.push(at.to_string());
        }
        // The last blocks are all the same one.
        let last = index.last().cloned();
        while index.len() > 1
            && index.last() == last.as_ref()
            && index[index.len() - 2..].iter().all(|at| Some(at) == last.as_ref())
        {
            index.pop();
        }
        self.array(
            &format!(
                "{doc}: the block of each 64 code points; the ones after the end have the last."
            ),
            &format!("{name}_INDEX"),
            "u16",
            &index,
        );
        self.array(&format!("{doc}: the blocks."), &format!("{name}_BLOCKS"), ty, &data);
    }
}

/// The place in `distinct` of each value, adding the new ones.
pub(crate) fn numbered<T: Ord + Clone>(
    values: impl IntoIterator<Item = T>,
    distinct: &mut Vec<T>,
) -> Vec<usize> {
    let mut places: BTreeMap<T, usize> =
        distinct.iter().cloned().enumerate().map(|(n, v)| (v, n)).collect();
    let mut out = Vec::new();
    for value in values {
        let next = places.len();
        out.push(*places.entry(value.clone()).or_insert_with(|| {
            distinct.push(value);
            next
        }));
    }
    out
}

fn breaks(ucd: &dyn Source, rust: &mut Rust) -> Result<(), String> {
    let grapheme = property(ucd, "auxiliary/GraphemeBreakProperty.txt", &GRAPHEME)?;
    let word = property(ucd, "auxiliary/WordBreakProperty.txt", &WORD)?;
    let sentence = property(ucd, "auxiliary/SentenceBreakProperty.txt", &SENTENCE)?;
    let pictographic = set(ucd, "emoji/emoji-data.txt", |f| f[0] == "Extended_Pictographic")?;
    let presentation = set(ucd, "emoji/emoji-data.txt", |f| f[0] == "Emoji_Presentation")?;
    let mut wide = set(ucd, "EastAsianWidth.txt", |f| f[0] == "W" || f[0] == "F")?;
    let zero = set(ucd, "extracted/DerivedGeneralCategory.txt", |f| {
        matches!(f[0], "Mn" | "Me" | "Cc" | "Cf")
    })?;
    let mut conjunct = vec![0u32; CODE_POINTS];
    Lines::new(ucd, "DerivedCoreProperties.txt")?.each(|cps, fields| {
        if fields[0] == "InCB" {
            let value =
                u32::try_from(CONJUNCT.iter().position(|name| Some(name) == fields.get(1))?)
                    .ok()?;
            cps.into_iter().for_each(|cp| conjunct[cp as usize] = value);
        }
        Some(())
    })?;
    let cased = set(ucd, "DerivedCoreProperties.txt", |f| f[0] == "Cased")?;
    let ignorable = set(ucd, "DerivedCoreProperties.txt", |f| f[0] == "Case_Ignorable")?;
    let dotted = set(ucd, "PropList.txt", |f| f[0] == "Soft_Dotted")?;
    let mut distinct = vec![0u32];
    let values = (0..CODE_POINTS).map(|cp| {
        wide[cp] |= presentation[cp];
        // The vowels and final consonants of Hangul go in the cell of the consonant before them.
        let joined = matches!(GRAPHEME[usize::from(grapheme[cp])], "V" | "T");
        let width = if (zero[cp] && cp != 0xAD) || joined { 1 } else { u32::from(wide[cp]) * 2 };
        u32::from(grapheme[cp])
            | conjunct[cp] << 4
            | u32::from(pictographic[cp]) << 6
            | u32::from(word[cp]) << 8
            | u32::from(sentence[cp]) << 16
            | width << 24
            | u32::from(cased[cp]) << 26
            | u32::from(ignorable[cp]) << 27
            | u32::from(dotted[cp]) << 28
    });
    let places = numbered(values.collect::<Vec<_>>(), &mut distinct);
    if distinct.len() > 256 {
        return Err(format!(
            "{} different sets of properties do not fit in a byte",
            distinct.len()
        ));
    }
    rust.by_code_point(
        "The place in `PROPERTIES` of each code point",
        "PROPERTIES_OF",
        "u8",
        &places,
    );
    let sets: Vec<String> =
        distinct.iter().map(|v| format!("{:#x}_{:04x}", v >> 16, v & 0xFFFF)).collect();
    rust.array(
        "The different sets of properties, packed as `properties.rs` says.",
        "PROPERTIES",
        "u32",
        &sets,
    );
    Ok(())
}

/// What normalization knows of a code point.
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Norm {
    class: u8,
    /// Whether it may not be in NFC, and in NFKC: 0 never changes, 1 may combine with what is before, 2 changes.
    composed: [u8; 2],
    canonical: Vec<u32>,
    compatible: Vec<u32>,
}

/// One step of a decomposition: whether it is of compatibility, and the code points.
type Steps = BTreeMap<u32, (bool, Vec<u32>)>;

/// The full decomposition of `cp`: every step applied until none is left, with those of compatibility if `all`.
fn full(steps: &Steps, cp: u32, all: bool, out: &mut Vec<u32>) {
    match steps.get(&cp) {
        Some((compatibility, to)) if all || !compatibility => {
            to.iter().for_each(|cp| full(steps, *cp, all, out))
        }
        _ => out.push(cp),
    }
}

fn normalization(ucd: &dyn Source, rust: &mut Rust) -> Result<(), String> {
    let (mut norms, mut steps) = (vec![Norm::default(); CODE_POINTS], Steps::new());
    Lines::new(ucd, "UnicodeData.txt")?.each(|cps, fields| {
        let cp = *cps.first()?;
        norms[cp as usize].class = fields.get(2)?.parse().ok()?;
        let (compatibility, to) = match fields.get(4)?.strip_prefix('<') {
            Some(tagged) => (true, tagged.split_once('>')?.1.trim()),
            None => (false, *fields.get(4)?),
        };
        if !to.is_empty() {
            steps.insert(cp, (compatibility, code_points(to)?));
        }
        Some(())
    })?;
    let mut excluded = BTreeSet::new();
    Lines::new(ucd, "DerivedNormalizationProps.txt")?.each(|cps, fields| {
        let form = match fields[0] {
            "Full_Composition_Exclusion" => {
                excluded.extend(cps);
                return Some(());
            }
            "NFC_QC" => 0,
            "NFKC_QC" => 1,
            _ => return Some(()),
        };
        let value = if *fields.get(1)? == "M" { 1 } else { 2 };
        cps.into_iter().for_each(|cp| norms[cp as usize].composed[form] = value);
        Some(())
    })?;
    let mut pairs = Vec::new();
    for (cp, (compatibility, to)) in &steps {
        let norm = &mut norms[*cp as usize];
        if !compatibility {
            full(&steps, *cp, false, &mut norm.canonical);
        }
        full(&steps, *cp, true, &mut norm.compatible);
        if let ([first, second], false, false) =
            (to.as_slice(), compatibility, excluded.contains(cp))
        {
            pairs.push((*first, *second, *cp));
        }
    }
    let mut distinct = vec![Norm::default()];
    let places = numbered(norms, &mut distinct);
    let mut strings: Vec<u32> = Vec::new();
    let mut place = |s: &[u32]| {
        let at = strings.windows(s.len().max(1)).position(|w| w == s).unwrap_or(strings.len());
        if at == strings.len() {
            strings.extend(s);
        }
        (if s.is_empty() { 0 } else { at }, s.len())
    };
    let records: Vec<String> = distinct
        .iter()
        .map(|n| {
            let ((canonical, c), (compatible, k)) = (place(&n.canonical), place(&n.compatible));
            let [nfc, nfkc] = n.composed;
            format!("Norm({}, {nfc}, {nfkc}, {canonical}, {c}, {compatible}, {k})", n.class)
        })
        .collect();
    rust.by_code_point("The place in `NORMS` of each code point", "NORMS_OF", "u16", &places);
    rust.array(
        "What normalization knows of the code points that are not inert.",
        "NORMS",
        "Norm",
        &records,
    );
    let strings: Vec<String> = strings.iter().map(|cp| format!("{cp:#x}")).collect();
    rust.array("The decompositions, one after the other.", "DECOMPOSED", "u32", &strings);
    pairs.sort_unstable();
    let pairs: Vec<String> =
        pairs.iter().map(|(a, b, c)| format!("({a:#x}, {b:#x}, {c:#x})")).collect();
    rust.array(
        "The pairs that compose, sorted, and what they give.",
        "COMPOSED",
        "(u32, u32, u32)",
        &pairs,
    );
    Ok(())
}

/// The code points as an array of three, with zeros at the end.
fn three(cps: &[u32]) -> Option<String> {
    let at = |n: usize| cps.get(n).copied().unwrap_or(0);
    (cps.len() <= 3).then(|| format!("[{:#x}, {:#x}, {:#x}]", at(0), at(1), at(2)))
}

fn case(ucd: &dyn Source, rust: &mut Rust) -> Result<(), String> {
    let (mut upper, mut title) = (BTreeMap::new(), BTreeMap::new());
    Lines::new(ucd, "UnicodeData.txt")?.each(|cps, fields| {
        let cp = *cps.first()?;
        for (map, field) in [(&mut upper, *fields.get(11)?), (&mut title, *fields.get(13)?)] {
            if !field.is_empty() {
                map.insert(cp, code_points(field)?);
            }
        }
        Some(())
    })?;
    Lines::new(ucd, "SpecialCasing.txt")?.each(|cps, fields| {
        // A fourth field that is not empty is a condition: `case.rs` has them.
        if fields.get(3).is_none_or(|condition| condition.is_empty()) {
            let cp = *cps.first()?;
            title.insert(cp, code_points(fields.get(1)?)?);
            upper.insert(cp, code_points(fields.get(2)?)?);
        }
        Some(())
    })?;
    let mut titles = Vec::new();
    for (cp, to) in title.iter().filter(|(cp, to)| upper.get(cp) != Some(to)) {
        titles.push(format!(
            "({cp:#x}, {})",
            three(to).ok_or("a title of more than three code points")?
        ));
    }
    rust.array(
        "The title case of the code points where it is not the upper case.",
        "TITLES",
        "(u32, [u32; 3])",
        &titles,
    );
    let mut folded = BTreeMap::new();
    Lines::new(ucd, "CaseFolding.txt")?.each(|cps, fields| {
        if matches!(fields[0], "C" | "F") {
            folded.insert(*cps.first()?, code_points(fields.get(1)?)?);
        }
        Some(())
    })?;
    let mut folds = Vec::new();
    for c in '\0'..=char::MAX {
        let to = folded.remove(&u32::from(c)).unwrap_or_else(|| vec![u32::from(c)]);
        if !c.to_lowercase().map(u32::from).eq(to.iter().copied()) {
            let to = three(&to).ok_or("a folding of more than three code points")?;
            folds.push(format!("({:#x}, {to})", u32::from(c)));
        }
    }
    rust.array(
        "The full case folding of the code points where it is not the lower case.",
        "FOLDS",
        "(u32, [u32; 3])",
        &folds,
    );
    Ok(())
}

/// The values of `Bidi_Class`, in the order of `rt_cldr::idna::Bidi`.
const BIDI: [&str; 23] = [
    "L", "R", "AL", "EN", "ES", "ET", "AN", "CS", "NSM", "BN", "B", "S", "WS", "ON", "LRE", "LRO",
    "RLE", "RLO", "PDF", "LRI", "RLI", "FSI", "PDI",
];
/// The values of `Joining_Type`, in the order of `rt_cldr::idna::Joining`.
const JOINING: [&str; 6] = ["U", "C", "D", "L", "R", "T"];
/// What UTS #46 does with a code point, in the order of `rt_cldr::idna::Status`.
const STATUS: [&str; 5] = ["disallowed", "valid", "mapped", "ignored", "deviation"];

/// The source of the tables of internationalized domain names, from the Unicode Character Database and the mapping
/// table of UTS #46.
///
/// # Errors
///
/// When a file is missing or a line does not read.
pub fn idna_tables(ucd: &dyn Source, idna: &dyn Source) -> Result<String, String> {
    let bidi = property(ucd, "extracted/DerivedBidiClass.txt", &BIDI)?;
    let joining = property(ucd, "extracted/DerivedJoiningType.txt", &JOINING)?;
    let mark =
        set(ucd, "extracted/DerivedGeneralCategory.txt", |f| matches!(f[0], "Mn" | "Mc" | "Me"))?;
    let mut status = vec![(0u8, Vec::new()); CODE_POINTS];
    Lines::new(idna, "IdnaMappingTable.txt")?.each(|cps, fields| {
        let does = u8::try_from(STATUS.iter().position(|name| *name == fields[0])?).ok()?;
        // A deviation is valid when the processing is not the transitional one, which rt does not have.
        let (does, to) = match fields[0] {
            "deviation" => (1, Vec::new()),
            "mapped" => (does, code_points(fields.get(1)?)?),
            _ => (does, Vec::new()),
        };
        cps.into_iter().for_each(|cp| status[cp as usize] = (does, to.clone()));
        Some(())
    })?;
    let mut distinct = Vec::new();
    let records = status.into_iter().enumerate().map(|(cp, (does, to))| {
        let packed = does | u8::from(mark[cp]) << 2 | joining[cp] << 3;
        (packed, bidi[cp], to)
    });
    let places = numbered(records.collect::<Vec<_>>(), &mut distinct);
    let mut strings: Vec<u32> = Vec::new();
    let records: Vec<String> = distinct
        .iter()
        .map(|(packed, bidi, to)| {
            let found = strings.windows(to.len().max(1)).position(|w| w == to);
            let at = if to.is_empty() { 0 } else { found.unwrap_or(strings.len()) };
            if at == strings.len() {
                strings.extend(to);
            }
            format!("Record({packed}, {bidi}, {at}, {})", to.len())
        })
        .collect();
    let mut rust = Rust::default();
    rust.line("//! Tables of UTS #46 17.0.0, written by `rt-cldrgen`: do not edit.");
    rust.line("");
    rust.line("use crate::idna::Record;");
    rust.by_code_point("The place in `RECORDS` of each code point", "RECORDS_OF", "u16", &places);
    rust.array(
        "What a domain name does with the code points, packed as `idna.rs` says.",
        "RECORDS",
        "Record",
        &records,
    );
    let strings: Vec<String> = strings.iter().map(|cp| format!("{cp:#x}")).collect();
    rust.array("The mappings, one after the other.", "MAPPED", "u32", &strings);
    Ok(rust.0)
}

/// The source of the tables.
///
/// # Errors
///
/// When a file is missing or a line does not read.
pub fn tables(ucd: &dyn Source) -> Result<String, String> {
    let mut rust = Rust::default();
    rust.line("//! Tables of the Unicode Character Database 17.0.0, written by `rt-cldrgen`: do not edit.");
    rust.line("");
    rust.line("use crate::normalize::Norm;");
    breaks(ucd, &mut rust)?;
    normalization(ucd, &mut rust)?;
    case(ucd, &mut rust)?;
    Ok(rust.0)
}
