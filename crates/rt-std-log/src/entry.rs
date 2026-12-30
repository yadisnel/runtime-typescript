//! The entries that the runtime itself writes (038 FR-003, FR-004), in the forms that `std/log/format.ts` gives to those of
//! the program.

use std::fmt::Write as _;

use rt_json_core::{Value as Json, to_string};
use rt_x509::time::civil_from_days;

/// The names of the levels, from the least to the most serious one. The place of a name is the number of its level.
const LEVELS: [&str; 6] = ["trace", "debug", "info", "warn", "error", "fatal"];
/// The number of `info`.
pub const INFO: u8 = 2;
const WARN: u8 = 3;
const ERROR: u8 = 4;
/// The number that is over every level, for the word that turns the entries off.
pub const OFF: u8 = 6;
const NONE: &str = "off";

const REDACTED: &str = "\"[redacted]\"";
const LEVEL_WIDTH: usize = 5;
/// Where the hour starts in the time of an entry, and where its milliseconds end.
const HOUR: usize = 11;
const MILLISECONDS: usize = 23;
const PLAIN: &str = "\u{1b}[0m";
const DIM: &str = "\u{1b}[2m";
const RED: &str = "\u{1b}[31m";
const YELLOW: &str = "\u{1b}[33m";
const GREEN: &str = "\u{1b}[32m";

const SECOND: i64 = 1_000_000;
const DAY: i64 = 86_400;

/// The form of an entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    /// A line of JSON.
    #[default]
    Json,
    /// A line of words.
    Text,
    /// A line of words with colours, for a terminal.
    Pretty,
}

impl Format {
    /// The one with a name. A name that is of none is [`Self::Json`], as in `rt:log`.
    #[must_use]
    pub fn named(name: &str) -> Self {
        match name {
            "text" => Self::Text,
            "pretty" => Self::Pretty,
            _ => Self::Json,
        }
    }
}

/// The least level of everything, and that of some modules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Levels {
    root: u8,
    modules: Vec<(String, u8)>,
}

impl Default for Levels {
    fn default() -> Self {
        Self { root: INFO, modules: Vec::new() }
    }
}

/// The number of a level, or [`OFF`].
fn number_of(word: &str) -> Option<u8> {
    let word = word.trim().to_lowercase();
    let place = LEVELS.iter().position(|name| *name == word).and_then(|place| u8::try_from(place).ok());
    place.or((word == NONE).then_some(OFF))
}

impl Levels {
    /// The levels of a text such as `info,rt:sql=debug`; none when a part of it is no level.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let mut levels = Self::default();
        for part in text.split(',') {
            match part.rsplit_once('=') {
                Some((module, word)) => levels.modules.push((module.trim().to_owned(), number_of(word)?)),
                None => levels.root = number_of(part)?,
            }
        }
        Some(levels)
    }

    /// The least level that is written of `module`: that of the longest name that is the module or a folder of it.
    #[must_use]
    pub fn least_of(&self, module: &str) -> u8 {
        let mut name = module;
        loop {
            // The last one that the text says counts.
            if let Some((_, least)) = self.modules.iter().rev().find(|(own, _)| own == name) {
                return *least;
            }
            match name.rsplit_once('/') {
                Some((folder, _)) => name = folder,
                None => return self.root,
            }
        }
    }
}

/// The value of a field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value<'a> {
    /// A text.
    Text(&'a str),
    /// A whole number.
    Whole(u64),
    /// A number with decimals.
    Decimal(f64),
}

fn quoted(text: &str) -> String {
    to_string(&Json::from(text)).expect("a text has a form in JSON")
}

impl Value<'_> {
    fn json(self) -> String {
        match self {
            Self::Text(text) => quoted(text),
            Self::Whole(number) => number.to_string(),
            Self::Decimal(number) => number.to_string(),
        }
    }
}

/// Whether a text can go in a line of words without quotes.
fn is_word(text: &str) -> bool {
    !text.is_empty() && !text.contains(|char: char| char.is_whitespace() || char.is_control() || "\"=".contains(char))
}

/// An entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry<'a> {
    /// When it was, in microseconds since 1970.
    pub micros: i64,
    /// The number of its level.
    pub level: u8,
    /// What it says, in one line.
    pub message: &'a str,
    /// Whose it is, such as `rt:http`.
    pub module: &'a str,
    /// The number of the core.
    pub core: i32,
    /// The trace that it belongs to; empty without one.
    pub trace: &'a str,
    /// Its fields, by their names.
    pub fields: &'a [(&'a str, Value<'a>)],
}

/// RFC 3339 with microseconds, in UTC.
fn written(micros: i64) -> String {
    let (seconds, rest) = (micros.div_euclid(SECOND), micros.rem_euclid(SECOND));
    let (days, clock) = (seconds.div_euclid(DAY), seconds.rem_euclid(DAY));
    let (year, month, day) = civil_from_days(days);
    let (hour, minute, second) = (clock / 3600, clock / 60 % 60, clock % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{rest:06}Z")
}

impl Entry<'_> {
    /// The entry as a line, with its end. The fields with one of the names of `hidden`, which are in lower case, do not
    /// show their value.
    #[must_use]
    pub fn line(&self, format: Format, hidden: &[String]) -> String {
        match format {
            Format::Json => self.json(hidden),
            Format::Text => self.text(hidden),
            Format::Pretty => self.pretty(hidden),
        }
    }

    fn level(&self) -> &'static str {
        LEVELS.get(usize::from(self.level)).copied().unwrap_or("fatal")
    }

    /// The fields as they are written in JSON, with whether the text of each one needs no quotes.
    fn shown(&self, hidden: &[String]) -> impl Iterator<Item = (&str, String, bool)> {
        self.fields.iter().map(|&(name, value)| {
            let is_hidden = hidden.contains(&name.to_lowercase());
            let written = if is_hidden { REDACTED.to_owned() } else { value.json() };
            (name, written, matches!(value, Value::Text(text) if is_word(text)))
        })
    }

    fn json(&self, hidden: &[String]) -> String {
        let (time, level, core) = (written(self.micros), self.level(), self.core);
        let (message, module) = (quoted(self.message), quoted(self.module));
        let mut line =
            format!(r#"{{"time":"{time}","level":"{level}","msg":{message},"module":{module},"core":{core}"#);
        if !self.trace.is_empty() {
            let _ = write!(line, r#","trace_id":{}"#, quoted(self.trace));
        }
        for (name, value, _) in self.shown(hidden) {
            let _ = write!(line, ",{}:{value}", quoted(name));
        }
        line.push_str("}\n");
        line
    }

    /// The trace and the fields as `name=value`.
    fn pairs(&self, hidden: &[String]) -> Vec<String> {
        let trace = (!self.trace.is_empty()).then(|| format!(" trace_id={}", self.trace));
        let fields = self.shown(hidden).map(|(name, value, is_short)| {
            format!(" {name}={}", if is_short { value.trim_matches('"') } else { &value })
        });
        trace.into_iter().chain(fields).collect()
    }

    fn text(&self, hidden: &[String]) -> String {
        let (time, level) = (written(self.micros), self.level().to_uppercase());
        let pairs = self.pairs(hidden).concat();
        format!("{time} {level:LEVEL_WIDTH$} {}: {}{pairs}\n", self.module, self.message)
    }

    fn pretty(&self, hidden: &[String]) -> String {
        let colour = match self.level {
            WARN => YELLOW,
            ERROR.. => RED,
            _ => GREEN,
        };
        let (time, level) = (written(self.micros), self.level().to_uppercase());
        let hour = time.get(HOUR..MILLISECONDS).unwrap_or_default();
        let mut line = format!("{DIM}{hour}{PLAIN} {colour}{level:LEVEL_WIDTH$}{PLAIN} {}", self.message);
        for pair in self.pairs(hidden) {
            let _ = write!(line, "{DIM}{pair}{PLAIN}");
        }
        line.push('\n');
        line
    }
}
