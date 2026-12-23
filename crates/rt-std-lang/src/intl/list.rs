//! `Intl.ListFormat`: a list in a sentence, `uno, dos y tres`.

use rt_cldr::Bundles;

/// `type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListType {
    /// `A, B and C`.
    Conjunction,
    /// `A, B or C`.
    Disjunction,
    /// `A, B, C`.
    Unit,
}

/// `style` of a list or of a relative time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    /// The words whole.
    Long,
    /// Shorter words.
    Short,
    /// The shortest ones.
    Narrow,
}

impl Width {
    /// What the keys of CLDR have after the name.
    pub(super) fn suffix(self) -> &'static str {
        match self {
            Width::Long => "",
            Width::Short => "-short",
            Width::Narrow => "-narrow",
        }
    }
}

/// A part of the text of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListPart<'p> {
    /// The element at a place of the list.
    Element(usize),
    /// What goes between them.
    Literal(&'p str),
}

/// What goes before, between and after two texts.
type Joint = [String; 3];

/// The joints of two and of the end before a text that `asks` for them.
#[derive(Clone, Debug)]
struct Changed {
    asks: fn(&str) -> bool,
    two: Joint,
    end: Joint,
}

/// A formatter of lists for a locale.
#[derive(Clone, Debug)]
pub struct ListFormat {
    two: Joint,
    start: Joint,
    middle: Joint,
    end: Joint,
    changed: Option<Changed>,
}

fn joint(pattern: &str) -> Joint {
    let (before, rest) = pattern.split_once("{0}").unwrap_or(("", pattern));
    let (between, after) = rest.split_once("{1}").unwrap_or((rest, ""));
    [before, between, after].map(str::to_owned)
}

impl ListFormat {
    /// The formatter of a locale written as CLDR does.
    #[must_use]
    pub fn new(bundles: &Bundles<'_>, locale: &str, of: ListType, width: Width) -> ListFormat {
        let name = match of {
            ListType::Conjunction => "standard",
            ListType::Disjunction => "or",
            ListType::Unit => "unit",
        };
        let texts = bundles.open("locales", locale);
        let pattern =
            |key: &str| joint(texts.str(&format!("listPattern/{name}{}/{key}", width.suffix())).unwrap_or("{0}, {1}"));
        let (two, end) = (pattern("2"), pattern("end"));
        let language = locale.split('_').next().unwrap_or(locale);
        let changed = change(language, &two[1]).or_else(|| change(language, &end[1])).map(|(asks, from, to)| {
            let replaced = |joint: &Joint| joint.clone().map(|text| if text == from { to.to_owned() } else { text });
            Changed { asks, two: replaced(&two), end: replaced(&end) }
        });
        ListFormat { start: pattern("start"), middle: pattern("middle"), two, end, changed }
    }

    /// The text of the list.
    #[must_use]
    pub fn format(&self, texts: &[&str]) -> String {
        let text = |part: ListPart<'_>| match part {
            ListPart::Element(at) => texts[at].to_owned(),
            ListPart::Literal(text) => text.to_owned(),
        };
        self.parts(texts).into_iter().map(text).collect()
    }

    /// The parts of the list of `texts`.
    #[must_use]
    pub fn parts(&self, texts: &[&str]) -> Vec<ListPart<'_>> {
        let Some((last, rest)) = texts.split_last() else { return Vec::new() };
        let mut before = Vec::new();
        let mut parts = vec![ListPart::Element(0)];
        for at in 1..texts.len() {
            let joint = if at == rest.len() {
                self.last_joint(rest.len(), last)
            } else if at == 1 {
                &self.start
            } else {
                &self.middle
            };
            before.push(ListPart::Literal(&joint[0]));
            parts.extend([ListPart::Literal(&joint[1]), ListPart::Element(at), ListPart::Literal(&joint[2])]);
        }
        let all = before.into_iter().rev().chain(parts);
        all.filter(|part| !matches!(part, ListPart::Literal(""))).collect()
    }

    /// What joins the last element to the `before` ones.
    fn last_joint(&self, before: usize, last: &str) -> &Joint {
        let [two, end] = match &self.changed {
            Some(changed) if (changed.asks)(last) => [&changed.two, &changed.end],
            _ => [&self.two, &self.end],
        };
        if before == 1 { two } else { end }
    }
}

/// The word that changes with the text after it: which texts ask for it, the word and what it becomes.
type Change = (fn(&str) -> bool, &'static str, &'static str);

fn change(language: &str, between: &str) -> Option<Change> {
    match (language, between) {
        ("es", " y ") => Some((sounds_as_i, " y ", " e ")),
        ("es", " o ") => Some((sounds_as_o, " o ", " u ")),
        ("he" | "iw", " ו") => Some((is_not_hebrew, " ו", " ו-")),
        _ => None,
    }
}

/// `y` is `e` before the sound of `i`, but not before a diphthong: `agua e hielo` is wrong.
fn sounds_as_i(text: &str) -> bool {
    let text = lowered(text);
    text.starts_with('i') || (text.starts_with("hi") && !text.starts_with("hia") && !text.starts_with("hie"))
}

/// `o` is `u` before the sound of `o`, and before 8 and 11.
fn sounds_as_o(text: &str) -> bool {
    let text = lowered(text);
    text.starts_with('o') || text.starts_with("ho") || text.starts_with('8') || text == "11" || text.starts_with("11 ")
}

/// The first three letters matter only.
fn lowered(text: &str) -> String {
    text.chars().take(3).map(|c| c.to_ascii_lowercase()).collect()
}

fn is_not_hebrew(text: &str) -> bool {
    !text.starts_with(|c| matches!(c, '\u{591}'..='\u{5f4}' | '\u{fb1d}'..='\u{fb4f}'))
}
