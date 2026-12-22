//! Upper, lower and title case with the rules of each language, and case folding. The mappings that need no context are
//! those of the standard library of Rust, which has the same version of Unicode.

use crate::normalize::{combining_class, decompose};
use crate::properties::Properties;
use crate::tables::{FOLDS, TITLES};

const DOT_ABOVE: u32 = 0x307;
const DOTTED_I: u32 = 0x130;
const DOTLESS_I: u32 = 0x131;
const SIGMA: u32 = 0x3A3;
const FINAL_SIGMA: u32 = 0x3C2;
const ARMENIAN_LIGATURE: u32 = 0x587;

/// A language with case rules of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    /// Any other.
    #[default]
    Root,
    /// Turkish and Azerbaijani: `i` and `ı` are different letters.
    Turkic,
    /// Lithuanian keeps the dot of `i` under an accent.
    Lithuanian,
    /// Greek loses its accents in upper case.
    Greek,
    /// Dutch has the letter `ij`.
    Dutch,
    /// Armenian starts a word with `Եվ` where it has the ligature `և`.
    Armenian,
}

impl Language {
    /// The rules of a language tag, `tr-TR`.
    #[must_use]
    pub fn of(tag: &str) -> Language {
        match tag.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase().as_str() {
            "tr" | "az" | "tur" | "aze" => Language::Turkic,
            "lt" | "lit" => Language::Lithuanian,
            "el" | "ell" => Language::Greek,
            "nl" | "nld" => Language::Dutch,
            "hy" | "hye" => Language::Armenian,
            _ => Language::Root,
        }
    }
}

/// Whether a cased letter comes next, past what case ignores.
fn meets_cased(cps: impl Iterator<Item = u32>) -> bool {
    cps.map(Properties::of).find(|p| !p.is_case_ignorable()).is_some_and(Properties::is_cased)
}

/// Whether a mark above comes next, before another base.
fn has_mark_above(after: &[u32]) -> bool {
    after.iter().map(|cp| combining_class(*cp)).find(|class| matches!(class, 0 | 230)) == Some(230)
}

/// The last code point before a dot that no mark above separates from it.
fn dotted_base(before: &[u32]) -> Option<u32> {
    before.iter().rev().copied().find(|cp| matches!(combining_class(*cp), 0 | 230))
}

fn push_lower(cp: u32, out: &mut Vec<u32>) {
    match char::from_u32(cp) {
        Some(c) => out.extend(c.to_lowercase().map(u32::from)),
        None => out.push(cp),
    }
}

fn push_upper(cp: u32, out: &mut Vec<u32>) {
    match char::from_u32(cp) {
        Some(c) => out.extend(c.to_uppercase().map(u32::from)),
        None => out.push(cp),
    }
}

/// `text` in lower case.
#[must_use]
pub fn lower(language: Language, text: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(text.len());
    for (at, &cp) in text.iter().enumerate() {
        let (before, after) = (&text[..at], &text[at + 1..]);
        match (cp, language) {
            (SIGMA, _) => {
                let ends = meets_cased(before.iter().rev().copied()) && !meets_cased(after.iter().copied());
                out.push(if ends { FINAL_SIGMA } else { SIGMA + 0x20 });
            }
            (DOTTED_I, Language::Turkic) => out.push(u32::from('i')),
            (DOT_ABOVE, Language::Turkic) if dotted_base(before) == Some(u32::from('I')) => {}
            (0x49, Language::Turkic) => {
                let marks = after.iter().take_while(|cp| !matches!(combining_class(**cp), 0 | 230)).count();
                let dotted = after.get(marks) == Some(&DOT_ABOVE);
                out.push(if dotted { u32::from('i') } else { DOTLESS_I });
            }
            (0x49 | 0x4A | 0x12E, Language::Lithuanian) if has_mark_above(after) => {
                push_lower(cp, &mut out);
                out.push(DOT_ABOVE);
            }
            (0xCC | 0xCD | 0x128, Language::Lithuanian) => {
                let accent = [(0xCC, 0x300), (0xCD, 0x301)].iter().find(|(c, _)| *c == cp).map_or(0x303, |(_, a)| *a);
                out.extend([u32::from('i'), DOT_ABOVE, accent]);
            }
            _ => push_lower(cp, &mut out),
        }
    }
    out
}

/// `text` in upper case.
#[must_use]
pub fn upper(language: Language, text: &[u32]) -> Vec<u32> {
    if language == Language::Greek {
        return greek_upper(text);
    }
    let mut out = Vec::with_capacity(text.len());
    for (at, &cp) in text.iter().enumerate() {
        match (cp, language) {
            (0x69, Language::Turkic) => out.push(DOTTED_I),
            (DOT_ABOVE, Language::Lithuanian) if is_soft_dotted(dotted_base(&text[..at])) => {}
            _ => push_upper(cp, &mut out),
        }
    }
    out
}

fn is_soft_dotted(cp: Option<u32>) -> bool {
    cp.is_some_and(|cp| Properties::of(cp).is_soft_dotted())
}

/// `word` with its first letter in title case and the rest in lower case.
#[must_use]
pub fn title(language: Language, word: &[u32]) -> Vec<u32> {
    let Some(first) = word.iter().position(|cp| Properties::of(*cp).is_cased()) else {
        return word.to_vec();
    };
    let (cp, mut rest) = (word[first], first + 1);
    let mut out = word[..first].to_vec();
    match (cp, language) {
        (0x69, Language::Turkic) => out.push(DOTTED_I),
        (ARMENIAN_LIGATURE, Language::Armenian) => out.extend([0x535, 0x57E]),
        (0x49 | 0x69, Language::Dutch) if matches!(word.get(rest), Some(0x4A | 0x6A)) => {
            out.extend([0x49, 0x4A]);
            rest += 1;
        }
        _ => match TITLES.binary_search_by_key(&cp, |(from, _)| *from) {
            Ok(found) => out.extend(TITLES[found].1.iter().filter(|cp| **cp != 0)),
            Err(_) => push_upper(cp, &mut out),
        },
    }
    // The rest keeps what was before it, for the sigma at the end of the word.
    let whole = lower(language, word);
    let start = lower(language, &word[..rest]).len().min(whole.len());
    out.extend(&whole[start..]);
    out
}

/// The full case folding of `text`, to compare without case.
pub fn fold(text: impl Iterator<Item = u32>) -> impl Iterator<Item = u32> {
    text.flat_map(|cp| {
        let mut out = Vec::with_capacity(1);
        match FOLDS.binary_search_by_key(&cp, |(from, _)| *from) {
            Ok(found) => out.extend(FOLDS[found].1.iter().filter(|cp| **cp != 0)),
            Err(_) => push_lower(cp, &mut out),
        }
        out
    })
}

/// What a Greek letter has besides its base.
#[derive(Clone, Copy, Debug, Default)]
struct Marks {
    accent: bool,
    /// Whether it had, or gets, a dialytika in the same code point, and whether one follows it.
    dialytika: (bool, bool),
    /// How many iotas under the letter.
    iotas: usize,
}

impl Marks {
    /// Adds a mark; `false` if `cp` is not one of those that Greek writes.
    fn add(&mut self, cp: u32) -> bool {
        match cp {
            0x300..=0x303 | 0x311 | 0x342 => self.accent = true,
            0x308 => self.dialytika.1 = true,
            0x344 => (self.accent, self.dialytika.1) = (true, true),
            0x345 => self.iotas += 1,
            0x304 | 0x306 | 0x313 | 0x314 | 0x343 => {}
            _ => return false,
        }
        true
    }
}

/// The capital of a Greek letter and what it has; `None` for what is not a Greek letter.
fn greek_letter(cp: u32) -> Option<(u32, Marks)> {
    if !matches!(cp, 0x370..=0x3FF | 0x1D26..=0x1D2A | 0x1F00..=0x1FFF | 0x2126) {
        return None;
    }
    let (mut base, mut marks) = (None, Marks::default());
    decompose(cp, false, |part| {
        if base.is_none() {
            base = Some(part);
        } else {
            marks.add(part);
        }
    });
    marks.dialytika = (marks.dialytika.1, false);
    let mut capital = Vec::new();
    push_upper(base?, &mut capital);
    let greek = matches!(capital[..], [0x391..=0x3AB | 0x370..=0x37F | 0x3CF..=0x3E1 | 0x3F0..=0x3FF]);
    (greek && Properties::of(cp).is_cased()).then(|| (capital[0], marks))
}

/// What a Greek letter leaves for the next one.
#[derive(Clone, Copy, Debug, Default)]
struct Before {
    in_word: bool,
    /// Whether it is a vowel that lost an accent and had no dialytika of its own, with the accent in the same code point and after.
    accent: (bool, bool),
}

/// Greek in upper case, as ICU writes it: without accents, except the one of the word `ή` («or»), and with a dialytika
/// on the vowel that was apart from the one before only because of its accent.
fn greek_upper(text: &[u32]) -> Vec<u32> {
    const ETA: u32 = 0x397;
    const VOWELS: [u32; 7] = [0x391, 0x395, ETA, 0x399, 0x39F, 0x3A5, 0x3A9];
    let mut out = Vec::with_capacity(text.len());
    let mut before = Before::default();
    let mut at = 0;
    while at < text.len() {
        let cp = text[at];
        let properties = Properties::of(cp);
        let in_word = if properties.is_case_ignorable() { before.in_word } else { properties.is_cased() };
        let last = std::mem::replace(&mut before, Before { in_word, accent: (false, false) });
        at += 1;
        let Some((mut capital, mut marks)) = greek_letter(cp) else {
            push_upper(cp, &mut out);
            continue;
        };
        if matches!(capital, 0x399 | 0x3A5) {
            marks.dialytika.0 |= last.accent.0;
            marks.dialytika.1 |= last.accent.1;
        }
        let composed = marks.accent;
        while text.get(at).is_some_and(|cp| marks.add(*cp)) {
            at += 1;
        }
        if VOWELS.contains(&capital) && marks.accent && !marks.dialytika.0 {
            before.accent = (composed, !composed);
        }
        let alone = !last.in_word && !meets_cased(text[at..].iter().copied());
        let or = capital == ETA && marks.accent && marks.iotas == 0 && alone;
        match capital {
            ETA if or && composed => capital = 0x389,
            0x399 | 0x3A5 if marks.dialytika.0 => {
                capital = if capital == 0x399 { 0x3AA } else { 0x3AB };
                marks.dialytika = (false, false);
            }
            _ => {}
        }
        out.push(capital);
        out.extend((marks.dialytika != (false, false)).then_some(0x308));
        out.extend((or && !composed).then_some(0x301));
        out.extend(std::iter::repeat_n(0x399, marks.iotas));
    }
    out
}
