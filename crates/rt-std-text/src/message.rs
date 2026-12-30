//! The messages of ICU `MessageFormat` 1 (049 FR-002, FR-003), as the compiler reads them to check their placeholders.
//! `std/i18n/pattern.ts` reads those that run, and refuses the same ones.

use std::iter::Peekable;
use std::str::CharIndices;

/// The case that every plural and every select has.
const OTHER: &str = "other";
const CATEGORIES: [&str; 6] = ["zero", "one", "two", "few", "many", OTHER];
const NUMBER_STYLES: [&str; 5] = ["integer", "percent", "::percent", "::compact-short", "::compact-long"];
const CURRENCY: &str = "::currency/";
const DATE_STYLES: [&str; 4] = ["short", "medium", "long", "full"];
const OFFSET: &str = "offset:";

/// What a placeholder takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Takes {
    /// Any value, whose text it writes.
    Any,
    /// The name of a case.
    Text,
    /// A number.
    Number,
    /// A date.
    Date,
}

/// A placeholder of a message.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Placeholder {
    /// Its name.
    pub name: String,
    /// What it takes.
    pub takes: Takes,
}

/// Why a text is no message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid(pub String);

/// The placeholders of `text`, each once for each thing that it takes, in order.
///
/// # Errors
///
/// What is wrong with the first part that is not of the syntax.
pub fn placeholders(text: &str) -> Result<Vec<Placeholder>, Invalid> {
    let mut reader = Reader { text, rest: text.char_indices().peekable(), found: Vec::new() };
    reader.parts(false, false)?;
    let mut found = reader.found;
    found.sort();
    found.dedup();
    Ok(found)
}

struct Reader<'t> {
    text: &'t str,
    rest: Peekable<CharIndices<'t>>,
    found: Vec<Placeholder>,
}

impl<'t> Reader<'t> {
    /// Reads the parts up to the end of the message, or up to the brace that closes a case.
    fn parts(&mut self, is_case: bool, in_plural: bool) -> Result<(), Invalid> {
        while let Some(&(at, unit)) = self.rest.peek() {
            match unit {
                '}' if is_case => return Ok(()),
                '}' => return Err(Invalid(format!("the brace at {} closes nothing", self.place(at)))),
                '{' => self.argument()?,
                '\'' => self.quoted(in_plural),
                _ => {
                    self.rest.next();
                }
            }
        }
        Ok(())
    }

    /// Passes over an apostrophe, and over what it quotes when it is before a character of the syntax.
    fn quoted(&mut self, in_plural: bool) {
        self.rest.next();
        let is_quoted = |unit: char| matches!(unit, '{' | '}') || (unit == '#' && in_plural);
        match self.rest.peek() {
            Some((_, '\'')) => {
                self.rest.next();
            }
            Some(&(_, unit)) if is_quoted(unit) => {
                while let Some((_, unit)) = self.rest.next() {
                    if unit == '\'' && self.rest.next_if(|(_, next)| *next == '\'').is_none() {
                        return;
                    }
                }
            }
            _ => {}
        }
    }

    fn argument(&mut self) -> Result<(), Invalid> {
        let start = self.at();
        self.rest.next();
        let name = self.name();
        if name.is_empty() {
            return Err(Invalid(format!("the brace at {} has no name after it", self.place(start))));
        }
        if self.eats('}') {
            self.take(name, Takes::Any);
            return Ok(());
        }
        self.expect(',', start)?;
        match self.name() {
            "number" => {
                self.style("number", start)?;
                self.take(name, Takes::Number);
                Ok(())
            }
            kind @ ("date" | "time") => {
                self.style(kind, start)?;
                self.take(name, Takes::Date);
                Ok(())
            }
            "plural" | "selectordinal" => {
                self.take(name, Takes::Number);
                self.expect(',', start)?;
                self.cases(start, true)
            }
            "select" => {
                self.take(name, Takes::Text);
                self.expect(',', start)?;
                self.cases(start, false)
            }
            kind => Err(Invalid(format!("`{kind}` is not a type of a placeholder"))),
        }
    }

    fn take(&mut self, name: &str, takes: Takes) {
        self.found.push(Placeholder { name: name.to_owned(), takes });
    }

    fn style(&mut self, kind: &str, start: usize) -> Result<(), Invalid> {
        if self.eats('}') {
            return Ok(());
        }
        self.expect(',', start)?;
        let from = self.at();
        while self.rest.next_if(|(_, unit)| *unit != '}').is_some() {}
        let style = self.text[from..self.at()].trim();
        self.expect('}', start)?;
        let is_currency = |code: &str| code.len() == 3 && code.bytes().all(|unit| unit.is_ascii_uppercase());
        let is_known = if kind == "number" {
            NUMBER_STYLES.contains(&style) || style.strip_prefix(CURRENCY).is_some_and(is_currency)
        } else {
            DATE_STYLES.contains(&style)
        };
        if is_known { Ok(()) } else { Err(Invalid(format!("`{style}` is not a style of `{kind}`"))) }
    }

    /// Reads the cases of a plural or of a select, with the brace that closes it.
    fn cases(&mut self, start: usize, is_plural: bool) -> Result<(), Invalid> {
        if is_plural {
            self.offset()?;
        }
        let mut seen: Vec<&str> = Vec::new();
        while !self.eats('}') {
            let name = self.name();
            if name.is_empty() && self.rest.peek().is_none() {
                return Err(self.open(start));
            }
            let is_exact = |name: &str| name.strip_prefix('=').is_some_and(is_whole);
            if name.is_empty() || (is_plural && !CATEGORIES.contains(&name) && !is_exact(name)) {
                let start = self.place(start);
                return Err(Invalid(format!("`{name}` is not a case of the placeholder at {start}")));
            }
            if seen.contains(&name) {
                return Err(Invalid(format!("the case `{name}` is there twice")));
            }
            seen.push(name);
            self.expect('{', start)?;
            self.parts(true, is_plural)?;
            self.expect('}', start)?;
        }
        if seen.contains(&OTHER) {
            return Ok(());
        }
        Err(Invalid(format!("the placeholder at {} has no case `{OTHER}`", self.place(start))))
    }

    /// The number that a plural takes from its own before it looks for the category, when it says one.
    fn offset(&mut self) -> Result<(), Invalid> {
        self.space();
        let at = self.at();
        if !self.text[at..].starts_with(OFFSET) {
            return Ok(());
        }
        while self.rest.next_if(|(place, _)| *place < at + OFFSET.len()).is_some() {}
        let number = self.name();
        if is_whole(number) { Ok(()) } else { Err(Invalid(format!("`{number}` is not the offset of a plural"))) }
    }

    fn space(&mut self) {
        while self.rest.next_if(|(_, unit)| unit.is_whitespace()).is_some() {}
    }

    /// The next word, which may be empty, without the space around it.
    fn name(&mut self) -> &'t str {
        self.space();
        let from = self.at();
        let ends = |unit: char| unit.is_whitespace() || matches!(unit, '{' | '}' | ',' | '\'' | '#');
        while self.rest.next_if(|(_, unit)| !ends(*unit)).is_some() {}
        let name = &self.text[from..self.at()];
        self.space();
        name
    }

    fn eats(&mut self, unit: char) -> bool {
        self.space();
        self.rest.next_if(|(_, next)| *next == unit).is_some()
    }

    fn expect(&mut self, unit: char, start: usize) -> Result<(), Invalid> {
        match self.rest.next() {
            Some((_, next)) if next == unit => Ok(()),
            Some((at, _)) => {
                let (start, at) = (self.place(start), self.place(at));
                Err(Invalid(format!("the placeholder at {start} has no `{unit}` at {at}")))
            }
            None => Err(self.open(start)),
        }
    }

    fn open(&self, start: usize) -> Invalid {
        Invalid(format!("the brace at {} is not closed", self.place(start)))
    }

    /// The byte of the next character.
    fn at(&mut self) -> usize {
        self.rest.peek().map_or(self.text.len(), |(at, _)| *at)
    }

    /// The place of a byte as a program counts it, in units of UTF-16.
    fn place(&self, at: usize) -> usize {
        self.text[..at].encode_utf16().count()
    }
}

fn is_whole(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|unit| unit.is_ascii_digit())
}
