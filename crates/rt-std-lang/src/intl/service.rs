//! What a program asks of `Intl`, with texts and numbers: `std/lang/intl.ts` holds the options that a formatter
//! resolved, and each question goes with them. The formatters are made once and kept by those options.

use std::cell::{OnceCell, RefCell};
use std::collections::VecDeque;
use std::fmt::{self, Write as _};
use std::rc::Rc;

use rt_cldr::{Array, Bundles, InvalidBundles, Table, Value};
use rt_collation::{Collation, Collations};

use super::dates::{DateTimeFormat, calendar::Calendar, primary_zone};
use super::decimal::Decimal;
use super::list::{ListFormat, ListPart};
use super::number::{Number, NumberFormat, PartKind};
use super::relative::RelativeTimeFormat;
use super::resolve::{self, InvalidOptions, Locales, Names, Options, PluralRules, Purpose};
use super::tag::Tag;

/// The Arab accounting dinar, which CLDR has among the currencies without a country and names in no language.
const UNNAMED_CURRENCY: &str = "XAD";

/// Ends each part of an answer.
const END: char = '\u{1e}';
/// Between the fields of a part.
const FIELD: char = '\u{1f}';
/// How many formatters a core keeps.
const KEPT: usize = 32;

/// The constructors of `Intl`. A date has one for each of its uses, whose usual fields are not the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    /// `NumberFormat`.
    Number,
    /// `DateTimeFormat`.
    Moment,
    /// `Date.prototype.toLocaleString`.
    DateAndTime,
    /// `Date.prototype.toLocaleDateString`.
    Date,
    /// `Date.prototype.toLocaleTimeString`.
    Time,
    /// `PluralRules`.
    Plural,
    /// `Collator`.
    Collator,
    /// `RelativeTimeFormat`.
    Relative,
    /// `ListFormat`.
    List,
    /// `DisplayNames`.
    Names,
    /// `Segmenter`.
    Segmenter,
}

impl Kind {
    const ALL: [Kind; 11] = [
        Kind::Number,
        Kind::Moment,
        Kind::DateAndTime,
        Kind::Date,
        Kind::Time,
        Kind::Plural,
        Kind::Collator,
        Kind::Relative,
        Kind::List,
        Kind::Names,
        Kind::Segmenter,
    ];

    /// The one with this number.
    #[must_use]
    pub fn numbered(number: u8) -> Option<Kind> {
        Kind::ALL.get(usize::from(number)).copied()
    }
}

/// The data of the locales of a program.
#[derive(Clone, Copy, Debug)]
pub struct Data<'a> {
    /// The bundles of CLDR.
    pub bundles: &'a [u8],
    /// The order of all texts.
    pub collation_root: &'a [u8],
    /// What each locale changes in it.
    pub collation_locales: &'a [u8],
    /// The tag of the locale of a program that asks for none.
    pub usual: &'a str,
}

/// The first bytes of the section of the locales, and the version of its layout.
const MAGIC: [u8; 4] = *b"RTLC";
const VERSION: u32 = 1;
/// The parts of the section.
const PARTS: usize = 4;
/// The magic, the version and the length of each part.
const HEADER: usize = 8 + PARTS * 4;

impl<'a> Data<'a> {
    /// The section `.rt_locales` of an executable (`contracts/sections.md`).
    ///
    /// # Panics
    ///
    /// When a part has 4 GiB, which the data of every locale is far from.
    #[must_use]
    pub fn to_section(&self) -> Vec<u8> {
        let parts = [self.usual.as_bytes(), self.bundles, self.collation_root, self.collation_locales];
        let mut out = MAGIC.to_vec();
        out.extend(VERSION.to_le_bytes());
        for part in parts {
            out.extend(u32::try_from(part.len()).expect("a part of less than 4 GiB").to_le_bytes());
        }
        out.extend(parts.concat());
        out
    }

    /// The data that a section has; none when it is not one of this version.
    #[must_use]
    pub fn from_section(section: &'a [u8]) -> Option<Self> {
        let (header, mut rest) = section.split_at_checked(HEADER)?;
        let word = |at: usize| Some(u32::from_le_bytes(header.get(at..at + 4)?.try_into().ok()?));
        if !header.starts_with(&MAGIC) || word(4)? != VERSION {
            return None;
        }
        let mut parts = [&[][..]; PARTS];
        for (at, part) in parts.iter_mut().enumerate() {
            (*part, rest) = rest.split_at_checked(word(8 + at * 4)? as usize)?;
        }
        let [usual, bundles, collation_root, collation_locales] = parts;
        Some(Self { bundles, collation_root, collation_locales, usual: std::str::from_utf8(usual).ok()? })
    }
}

/// A formatter that a core keeps.
#[derive(Debug)]
enum Made<'a> {
    Number(Box<NumberFormat<'a>>),
    Date(Box<DateTimeFormat<'a>>),
    Plural(Box<PluralRules<'a>>),
    Collator(Box<Collation>),
    Relative(Box<RelativeTimeFormat<'a>>),
    List(Box<ListFormat>),
    Names(Box<Names<'a>>),
}

/// The formatters of a core, by what they are and the options that they resolved.
type Kept<'a> = VecDeque<(Kind, String, Rc<Made<'a>>)>;

/// What answers the questions of a core.
#[derive(Debug)]
pub struct Service<'a> {
    data: Data<'a>,
    bundles: Bundles<'a>,
    /// Read the first time that two texts are compared.
    collations: OnceCell<Collations>,
    zone: String,
    kept: RefCell<Kept<'a>>,
}

/// A question that a formatter of its kind does not have, which only a defect of `std/lang/` asks.
fn no_question(kind: Kind) -> InvalidOptions {
    InvalidOptions::Type(format!("{kind:?} has no answer to this question."))
}

/// The parts of a text: `kind`, its text and the fields that some have.
fn put_part(out: &mut String, fields: &[&dyn fmt::Display]) {
    for (at, field) in fields.iter().enumerate() {
        if at > 0 {
            out.push(FIELD);
        }
        write!(out, "{field}").expect("a text takes any other");
    }
    out.push(END);
}

/// Each of `all` with a space at its end.
fn spaced<T: fmt::Display>(all: Vec<T>) -> String {
    let mut out = String::new();
    for one in all {
        write!(out, "{one} ").expect("a text takes any other");
    }
    out
}

/// The number that `text`, a literal of a program, is.
fn number_of(text: &str) -> Number {
    match text {
        "Infinity" | "+Infinity" => Number::Infinity { negative: false },
        "-Infinity" => Number::Infinity { negative: true },
        _ => Decimal::parse(text).map_or(Number::Nan, Number::Finite),
    }
}

/// The two ends of a range.
fn ends(question: &str) -> (&str, &str) {
    question.split_once(FIELD).unwrap_or((question, question))
}

fn float(text: &str) -> f64 {
    text.parse().unwrap_or(f64::NAN)
}

fn whole(text: &str) -> i64 {
    text.parse().unwrap_or_default()
}

impl<'a> Service<'a> {
    /// The service of a core whose clocks are those of `zone`.
    ///
    /// # Errors
    ///
    /// When the data is not that of rt.
    pub fn new(data: Data<'a>, zone: &str) -> Result<Service<'a>, InvalidBundles> {
        let bundles = Bundles::new(data.bundles)?;
        Ok(Service { data, bundles, collations: OnceCell::new(), zone: zone.to_owned(), kept: RefCell::default() })
    }

    fn collations(&self) -> &Collations {
        let read = || Collations::from_bytes(self.data.collation_root, self.data.collation_locales);
        self.collations.get_or_init(|| read().expect("the data of the collations is that of rt"))
    }

    /// The canonical form of tags, each followed by a space, without those repeated.
    fn tags(&self, texts: &str) -> Result<Vec<Tag>, InvalidOptions> {
        let mut tags: Vec<Tag> = Vec::new();
        for text in texts.split_terminator(' ') {
            let tag = Tag::canonical(&self.bundles, text)
                .ok_or_else(|| InvalidOptions::Range(format!("Incorrect locale information provided: {text}")))?;
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        Ok(tags)
    }

    /// The options of a formatter of `kind`, completed.
    ///
    /// # Errors
    ///
    /// When a tag is not one, or an option has a value that it does not take.
    pub fn resolve(&self, kind: Kind, locales: &str, asked: &str) -> Result<String, InvalidOptions> {
        let (tags, asked, bundles) = (self.tags(locales)?, &Options::parse(asked), &self.bundles);
        let locales = &Locales { asked: &tags, usual: self.data.usual };
        let date = |purpose| resolve::date_options(bundles, locales, asked, purpose, &self.zone);
        let resolved = match kind {
            Kind::Number => resolve::number_options(bundles, locales, asked),
            Kind::Moment => date(Purpose::Any),
            Kind::DateAndTime => date(Purpose::All),
            Kind::Date => date(Purpose::Date),
            Kind::Time => date(Purpose::Time),
            Kind::Plural => resolve::plural_options(bundles, locales, asked),
            Kind::Collator => resolve::collator_options(bundles, self.collations(), locales, asked),
            Kind::Relative => resolve::relative_options(bundles, locales, asked),
            Kind::List => resolve::list_options(bundles, locales, asked),
            Kind::Names => resolve::name_options(bundles, locales, asked),
            Kind::Segmenter => resolve::segment_options(bundles, locales, asked),
        };
        resolved.map(|resolved| resolved.to_string())
    }

    /// The canonical form of tags, each followed by a space (`Intl.getCanonicalLocales`).
    ///
    /// # Errors
    ///
    /// When one is not a tag.
    pub fn canonical(&self, locales: &str) -> Result<String, InvalidOptions> {
        Ok(spaced(self.tags(locales)?))
    }

    /// Those of some tags that there are texts for (`supportedLocalesOf`).
    ///
    /// # Errors
    ///
    /// When one is not a tag, or `asked` has a wrong `localeMatcher`.
    pub fn supported(&self, locales: &str, asked: &str) -> Result<String, InvalidOptions> {
        let tags = self.tags(locales)?;
        let locales = Locales { asked: &tags, usual: self.data.usual };
        let found = resolve::supported(&self.bundles, &locales, &Options::parse(asked))?;
        Ok(spaced(found))
    }

    /// The values of an option, each followed by a space (`Intl.supportedValuesOf`).
    ///
    /// # Errors
    ///
    /// When there is no list for `key`.
    pub fn values(&self, key: &str) -> Result<String, InvalidOptions> {
        let mut values: Vec<&str> = match key {
            "calendar" => Calendar::all().collect(),
            "collation" => resolve::collation_names(self.collations()),
            "currency" => self.currencies(),
            "numberingSystem" => resolve::numbering_systems(&self.bundles),
            "timeZone" => rt_tz::names().filter(|name| primary_zone(&self.bundles, name) == *name).collect(),
            "unit" => resolve::UNITS.to_vec(),
            _ => return Err(InvalidOptions::Range(format!("Invalid key : {key}"))),
        };
        values.sort_unstable();
        values.dedup();
        Ok(spaced(values))
    }

    /// The codes of the currencies that some country has or had and that have a name.
    fn currencies(&self) -> Vec<&'a str> {
        let data = self.bundles.without_locale("curr");
        let map = data.and_then(|data| data.get("CurrencyMap")?.as_table());
        let countries = map.into_iter().flat_map(Table::iter).filter_map(|(_, of)| of.as_array());
        let entries = countries.flat_map(Array::iter).filter_map(|entry| entry.as_table()?.get("id"));
        entries.filter_map(Value::as_str).filter(|code| *code != UNNAMED_CURRENCY).collect()
    }

    /// The formatter of `kind` with the options that [`Service::resolve`] gave.
    fn made(&self, kind: Kind, resolved: &str) -> Result<Rc<Made<'a>>, InvalidOptions> {
        let mut kept = self.kept.borrow_mut();
        if let Some(at) = kept.iter().position(|(of, options, _)| *of == kind && options == resolved) {
            // The last one used is the first to be looked for.
            if at > 0 {
                let entry = kept.remove(at).expect("an entry that is there");
                kept.push_front(entry);
            }
            return Ok(Rc::clone(&kept[0].2));
        }
        let (options, bundles) = (&Options::parse(resolved), &self.bundles);
        let made = Rc::new(match kind {
            Kind::Number => Made::Number(Box::new(resolve::number_format(bundles, options))),
            Kind::Moment | Kind::DateAndTime | Kind::Date | Kind::Time => {
                Made::Date(Box::new(resolve::date_format(bundles, options)))
            }
            Kind::Plural => Made::Plural(Box::new(resolve::plural_rules(bundles, options))),
            Kind::Collator => Made::Collator(Box::new(resolve::collation(self.collations(), options))),
            Kind::Relative => Made::Relative(Box::new(resolve::relative_format(bundles, options))),
            Kind::List => Made::List(Box::new(resolve::list_format(bundles, options))),
            Kind::Names => Made::Names(Box::new(resolve::display_names(bundles, options))),
            Kind::Segmenter => return Err(no_question(kind)),
        });
        kept.truncate(KEPT - 1);
        kept.push_front((kind, resolved.to_owned(), Rc::clone(&made)));
        Ok(made)
    }

    /// The text of a number for a `NumberFormat`.
    ///
    /// # Errors
    ///
    /// None for options that [`Service::resolve`] gave.
    pub fn number(&self, resolved: &str, value: f64) -> Result<String, InvalidOptions> {
        match &*self.made(Kind::Number, resolved)? {
            Made::Number(format) => Ok(super::number::joined(&format.parts(&Number::from(value)))),
            _ => Err(no_question(Kind::Number)),
        }
    }

    /// The text of an instant, in milliseconds, for a formatter of dates of `kind`.
    ///
    /// # Errors
    ///
    /// None for options that [`Service::resolve`] gave for the same kind.
    pub fn date(&self, kind: Kind, resolved: &str, time: i64) -> Result<String, InvalidOptions> {
        match &*self.made(kind, resolved)? {
            Made::Date(format) => Ok(format.format(time)),
            _ => Err(no_question(kind)),
        }
    }

    /// The order of two texts for a `Collator`.
    ///
    /// # Errors
    ///
    /// None for options that [`Service::resolve`] gave.
    pub fn compare(&self, resolved: &str, a: &str, b: &str) -> Result<std::cmp::Ordering, InvalidOptions> {
        match &*self.made(Kind::Collator, resolved)? {
            Made::Collator(collation) => Ok(self.collations().compare(collation, a, b)),
            _ => Err(no_question(Kind::Collator)),
        }
    }

    /// The answer of a formatter of `kind` to the question `question`, which starts with a letter:
    ///
    /// - `p` and a value: its parts, each with its kind, its text and, in a relative time, its unit;
    /// - `r` and two values: the text of the range; `s`, its parts, with the end that each is of;
    /// - `c` and a value: its category of plural, or the name of a code; `d` and two values: that of a range;
    /// - `f` and a value: its text;
    /// - `l` and the elements of a list: what goes before each element and after the last;
    /// - `o`: what `resolvedOptions` gives, when it is not the options themselves.
    ///
    /// # Errors
    ///
    /// When a value is not one that the formatter takes.
    pub fn ask(&self, kind: Kind, resolved: &str, question: &str) -> Result<String, InvalidOptions> {
        let made = self.made(kind, resolved)?;
        let about = question.chars().next().ok_or_else(|| no_question(kind))?;
        let value = &question[about.len_utf8()..];
        match (&*made, about) {
            (Made::Number(format), _) => numbers(format, about, value).ok_or_else(|| no_question(kind)),
            (Made::Date(format), 'o') => Ok(resolve::date_resolved(&Options::parse(resolved), format).to_string()),
            (Made::Date(format), _) => dates(format, about, value).ok_or_else(|| no_question(kind)),
            (Made::Plural(rules), 'c') => Ok(rules.select(float(value)).name().to_owned()),
            (Made::Plural(rules), 'd') => {
                let (start, end) = ends(value);
                Ok(rules.select_range(float(start), float(end)).name().to_owned())
            }
            (Made::Relative(format), 'f' | 'p') => relative(format, about, value),
            (Made::List(format), 'l') => Ok(literals(format, value)),
            // A code without a name has no part.
            (Made::Names(names), 'c') => {
                Ok(names.of(&self.bundles, value)?.map_or_else(String::new, |name| format!("{name}{END}")))
            }
            _ => Err(no_question(kind)),
        }
    }
}

fn numbers(format: &NumberFormat<'_>, about: char, value: &str) -> Option<String> {
    let mut out = String::new();
    if about == 'f' || about == 'p' {
        let parts = format.parts(&number_of(value));
        if about == 'f' {
            return Some(super::number::joined(&parts));
        }
        for part in parts {
            put_part(&mut out, &[&part.kind.name(), &part.text]);
        }
        return Some(out);
    }
    let (start, end) = ends(value);
    let parts = format.range_parts(&number_of(start), &number_of(end));
    match about {
        'r' => return Some(super::number::range_text(&parts)),
        's' => {}
        _ => return None,
    }
    for (source, part) in parts {
        put_part(&mut out, &[&part.kind.name(), &part.text, &source.name()]);
    }
    Some(out)
}

fn dates(format: &DateTimeFormat<'_>, about: char, value: &str) -> Option<String> {
    let mut out = String::new();
    if about == 'p' {
        for part in format.parts(whole(value)) {
            put_part(&mut out, &[&part.kind.name(), &part.text]);
        }
        return Some(out);
    }
    let (start, end) = ends(value);
    let (start, end) = (whole(start), whole(end));
    match about {
        'r' => return Some(format.format_range(start, end)),
        's' => {}
        _ => return None,
    }
    for (source, part) in format.range_parts(start, end) {
        put_part(&mut out, &[&part.kind.name(), &part.text, &source.name()]);
    }
    Some(out)
}

/// The answer about a value and its unit.
fn relative(format: &RelativeTimeFormat<'_>, about: char, value: &str) -> Result<String, InvalidOptions> {
    let (value, unit) = ends(value);
    let unit = resolve::time_unit(unit)?;
    let parts = format.parts(float(value), unit);
    let mut out = String::new();
    for part in parts {
        if about == 'f' {
            out.push_str(&part.text);
        } else if part.kind == PartKind::Literal {
            put_part(&mut out, &[&part.kind.name(), &part.text]);
        } else {
            put_part(&mut out, &[&part.kind.name(), &part.text, &unit.name()]);
        }
    }
    Ok(out)
}

/// What a list writes before each of its elements, which come each with its end, and after the last.
fn literals(format: &ListFormat, elements: &str) -> String {
    let elements: Vec<&str> = elements.split_terminator(END).collect();
    let mut out = String::new();
    for part in format.parts(&elements) {
        match part {
            ListPart::Element(_) => out.push(END),
            ListPart::Literal(text) => out.push_str(text),
        }
    }
    out.push(END);
    out
}
