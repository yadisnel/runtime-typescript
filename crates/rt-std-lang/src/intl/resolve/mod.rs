//! The options of the formatters of `Intl`: what a program asks for, checked and completed as ECMA-402 says. The answer
//! is what `resolvedOptions` gives.

mod collator;
mod date;
mod digits;
mod locale;
mod number;
mod words;

use std::fmt;

pub use self::collator::{collation, collation_names, collator_options};
pub use self::date::{Purpose, date_format, date_options, date_resolved};
pub use self::locale::{Locales, available, numbering_systems};
pub(super) use self::number::UNITS;
pub use self::number::{number_format, number_options};
pub use self::words::{
    Names, PluralRules, display_names, list_format, list_options, name_options, plural_options, plural_rules,
    relative_format, relative_options, segment_options, supported, time_unit,
};

/// Between two options, and between the name of one and its value.
const BETWEEN: char = '\u{1e}';
const ASSIGNED: char = '\u{1f}';
/// The longest and the shortest part of a type such as `islamic-civil`.
const TYPE_PART: std::ops::RangeInclusive<usize> = 3..=8;

/// Why options are not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InvalidOptions {
    /// A `RangeError`.
    Range(String),
    /// A `TypeError`.
    Type(String),
}

impl fmt::Display for InvalidOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (InvalidOptions::Range(text) | InvalidOptions::Type(text)) = self;
        f.write_str(text)
    }
}

fn out_of_range(option: &str, value: &str) -> InvalidOptions {
    InvalidOptions::Range(format!("Value {value} out of range for Intl options property {option}"))
}

/// The names of a table of values.
fn names<T>(all: &[(&'static str, T)]) -> Vec<&'static str> {
    all.iter().map(|(name, _)| *name).collect()
}

/// What the value of an option means in one of those tables.
fn meant<T: Copy>(all: &[(&'static str, T)], options: &Options, name: &str) -> Option<T> {
    let value = options.get(name)?;
    all.iter().find(|(own, _)| *own == value).map(|(_, meant)| *meant)
}

/// Options as texts, by name: those of a program or the resolved ones, which keep their order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options(Vec<(String, String)>);

impl Options {
    /// Reads the form that [`fmt::Display`] writes.
    #[must_use]
    pub fn parse(text: &str) -> Options {
        let pairs = text.split(BETWEEN).filter_map(|pair| pair.split_once(ASSIGNED));
        Options(pairs.map(|(name, value)| (name.to_owned(), value.to_owned())).collect())
    }

    /// The value of an option.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(own, _)| own == name).map(|(_, value)| value.as_str())
    }

    /// Adds an option at the end.
    pub fn put(&mut self, name: &str, value: impl fmt::Display) {
        self.0.push((name.to_owned(), value.to_string()));
    }

    /// Adds the options of `others` at the end.
    fn extend(&mut self, others: Options) {
        self.0.extend(others.0);
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn put_some(&mut self, name: &str, value: Option<impl fmt::Display>) {
        if let Some(value) = value {
            self.put(name, value);
        }
    }

    /// The number of an option, 0 without it.
    fn number<N: std::str::FromStr + Default>(&self, name: &str) -> N {
        self.get(name).and_then(|value| value.parse().ok()).unwrap_or_default()
    }

    /// Checks `localeMatcher`. Both ways of choosing a locale are the same one here.
    fn matcher(&self) -> Result<(), InvalidOptions> {
        self.one_of("localeMatcher", &["lookup", "best fit"]).map(|_| ())
    }

    /// The value of an option that takes one of `values`.
    fn one_of<'v>(&self, name: &str, values: &[&'v str]) -> Result<Option<&'v str>, InvalidOptions> {
        let Some(asked) = self.get(name) else { return Ok(None) };
        values.iter().find(|value| **value == asked).copied().map(Some).ok_or_else(|| out_of_range(name, asked))
    }

    /// The same with the first of `values` when it is not there.
    fn one_or_first<'v>(&self, name: &str, values: &[&'v str]) -> Result<&'v str, InvalidOptions> {
        Ok(self.one_of(name, values)?.or(values.first().copied()).unwrap_or_default())
    }

    /// The whole number of an option between two.
    fn between(&self, name: &str, least: u16, most: u16) -> Result<Option<u16>, InvalidOptions> {
        let Some(asked) = self.get(name) else { return Ok(None) };
        let number = asked.parse().unwrap_or(f64::NAN);
        if !(f64::from(least)..=f64::from(most)).contains(&number) {
            return Err(InvalidOptions::Range(format!("{name} value is out of range.")));
        }
        Ok((least..=most).rev().find(|whole| f64::from(*whole) <= number))
    }

    /// The value of an option that names something, `islamic-civil`, in small letters.
    fn type_name(&self, name: &str) -> Result<Option<String>, InvalidOptions> {
        let Some(asked) = self.get(name) else { return Ok(None) };
        let is_part = |part: &str| TYPE_PART.contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric());
        if !asked.split('-').all(is_part) {
            return Err(InvalidOptions::Range(format!("Invalid {name} : {asked}")));
        }
        Ok(Some(asked.to_ascii_lowercase()))
    }
}

impl fmt::Display for Options {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|(name, value)| write!(f, "{name}{ASSIGNED}{value}{BETWEEN}"))
    }
}
