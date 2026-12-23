//! The templates of `Template` (025 FR-006), as the compiler reads them to check their variables.
//! `std/text/template.ts` reads those that run, and gives the same errors.

use std::ops::Range;

const OPEN: &str = "{{";
const CLOSE: &str = "}}";
const ELSE: &str = "else";
/// The filters of a value.
const FILTERS: [&str; 4] = ["lower", "title", "trim", "upper"];

/// The variable that a tag names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    /// `customer.name` has two names. The first one may be `this`.
    pub names: Vec<String>,
    /// The bytes of the template where it is.
    pub at: Range<usize>,
}

/// What is wrong with a template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid {
    /// The words of the error that `Template.compile` throws.
    pub message: String,
    /// The bytes of the template that it is about.
    pub at: Range<usize>,
}

/// The blocks of a template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Its parts are written once for each element of the variable.
    Each,
    /// Its parts are written when the variable is true.
    If,
}

impl Kind {
    const ALL: [Self; 2] = [Self::Each, Self::If];

    const fn name(self) -> &'static str {
        match self {
            Self::Each => "each",
            Self::If => "if",
        }
    }
}

/// A part of a template that names a variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// The text of the variable.
    Value(Variable),
    /// A block of the variable.
    Block {
        /// Which one.
        kind: Kind,
        /// Its variable.
        variable: Variable,
        /// What it has before its `else`.
        parts: Vec<Self>,
        /// What it has after it.
        otherwise: Vec<Self>,
    },
}

/// A block that has no end yet.
#[derive(Default)]
struct Open {
    /// With the bytes of its tag; none for the whole template.
    block: Option<(Kind, Variable, Range<usize>)>,
    parts: Vec<Part>,
    /// What comes after its `else`, when it has one.
    otherwise: Option<Vec<Part>>,
}

impl Open {
    fn add(&mut self, part: Part) {
        self.otherwise.as_mut().unwrap_or(&mut self.parts).push(part);
    }
}

/// The parts of the template `source` that name a variable.
///
/// # Errors
///
/// What is wrong with the template.
///
/// ```rust
/// use rt_std_text::template::{Part, parts};
/// let parts = |source| parts(source).map_err(|invalid| invalid.message);
/// let hello = parts("Hello {{ user.name | upper }}").unwrap();
/// assert!(matches!(&hello[..], [Part::Value(variable)] if variable.names == ["user", "name"] && variable.at == (9..18)));
/// assert_eq!(parts("{{/if}}"), Err("'if' ends a block that is not open".into()));
/// ```
pub fn parts(source: &str) -> Result<Vec<Part>, Invalid> {
    let mut around = Vec::new();
    let mut inner = Open::default();
    let mut from = 0;
    while let Some(start) = source[from..].find(OPEN).map(|found| from + found) {
        let Some(length) = source[start..].find(CLOSE) else {
            let units = source[..start].encode_utf16().count();
            return Err(Invalid { message: format!("the tag at {units} has no end"), at: start..source.len() });
        };
        let end = start + length;
        let tag = Tag { source, at: trimmed(source, start + OPEN.len()..end) };
        from = end + CLOSE.len();
        inner = tag.read(inner, &mut around).map_err(|(message, at)| {
            // A tag without the name that it needs is wrong as a whole.
            let at = if at.is_empty() { start..from } else { at };
            Invalid { message, at }
        })?;
    }
    match inner.block {
        Some((kind, _, at)) => Err(Invalid { message: format!("the block '{}' has no end", kind.name()), at }),
        None => Ok(inner.parts),
    }
}

/// A message and the bytes that it is about.
type Wrong = (String, Range<usize>);

/// What is between the braces of a tag, without the spaces around it.
struct Tag<'s> {
    source: &'s str,
    at: Range<usize>,
}

impl Tag<'_> {
    /// Reads the tag in the block `inner`, and gives the block that the next tag is in.
    fn read(&self, inner: Open, around: &mut Vec<Open>) -> Result<Open, Wrong> {
        let text = &self.source[self.at.clone()];
        if text.starts_with('#') {
            let block = self.start()?;
            around.push(inner);
            return Ok(block);
        }
        if text.starts_with('/') {
            return self.end(inner, around);
        }
        if text == ELSE {
            return self.otherwise(inner);
        }
        self.value(inner)
    }

    fn start(&self) -> Result<Open, Wrong> {
        let name =
            self.at.start + 1..self.source[self.at.clone()].find(' ').map_or(self.at.end, |at| self.at.start + at);
        let word = &self.source[name.clone()];
        let Some(kind) = Kind::ALL.into_iter().find(|kind| kind.name() == word) else {
            return Err((format!("'{word}' is not a block of a template"), name));
        };
        let variable = self.variable(name.end..self.at.end)?;
        Ok(Open { block: Some((kind, variable, self.at.clone())), ..Open::default() })
    }

    fn end(&self, inner: Open, around: &mut Vec<Open>) -> Result<Open, Wrong> {
        let name = &self.source[trimmed(self.source, self.at.start + 1..self.at.end)];
        let block = inner.block.filter(|(kind, ..)| kind.name() == name);
        let Some(((kind, variable, _), mut outer)) = block.zip(around.pop()) else {
            return Err((format!("'{name}' ends a block that is not open"), self.at.clone()));
        };
        let otherwise = inner.otherwise.unwrap_or_default();
        outer.add(Part::Block { kind, variable, parts: inner.parts, otherwise });
        Ok(outer)
    }

    fn otherwise(&self, inner: Open) -> Result<Open, Wrong> {
        if inner.block.is_none() || inner.otherwise.is_some() {
            return Err(("an 'else' without its block".to_owned(), self.at.clone()));
        }
        Ok(Open { otherwise: Some(Vec::new()), ..inner })
    }

    fn value(&self, mut inner: Open) -> Result<Open, Wrong> {
        let mut from = self.at.start;
        let mut pieces = self.source[self.at.clone()].split('|').map(|piece| {
            let at = from..from + piece.len();
            from = at.end + 1;
            trimmed(self.source, at)
        });
        let variable = pieces.next().unwrap_or_default();
        if let Some(unknown) = pieces.find(|at| !FILTERS.contains(&&self.source[at.clone()])) {
            let message = format!("'{}' is not a filter of a template", &self.source[unknown.clone()]);
            return Err((message, unknown));
        }
        inner.add(Part::Value(self.variable(variable)?));
        Ok(inner)
    }

    /// The variable at the bytes `at`, without the spaces around it.
    fn variable(&self, at: Range<usize>) -> Result<Variable, Wrong> {
        let at = trimmed(self.source, at);
        let text = &self.source[at.clone()];
        let names: Vec<String> = text.split('.').map(str::to_owned).collect();
        if names.iter().any(|name| name.is_empty() || name.contains(' ')) {
            return Err((format!("'{text}' is not a variable of a template"), at));
        }
        Ok(Variable { names, at })
    }
}

/// The bytes `at` of `source` without the spaces at both ends that `trim` of JavaScript takes off.
fn trimmed(source: &str, at: Range<usize>) -> Range<usize> {
    let is_space = |c: char| c == '\u{feff}' || c.is_whitespace() && c != '\u{85}';
    let text = source[at.clone()].trim_end_matches(is_space);
    let end = at.start + text.len();
    end - text.trim_start_matches(is_space).len()..end
}
