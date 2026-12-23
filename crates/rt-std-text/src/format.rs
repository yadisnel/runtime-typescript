//! The templates of `format` (025 FR-002): their texts and their placeholders, `{argument:specifiers}`.
//! `std/text/spec.ts` reads those of a template that is known only when the program runs.

use std::ops::Range;

/// The kinds that write a number in another way: hexadecimal, octal, binary and with an exponent.
pub const NUMBER_KINDS: &str = "xXobe";
/// The kind that writes a value as in the code of a program.
const DEBUG: char = '?';
const ALIGNMENTS: &str = "<^>";
const DIGITS: &str = "0123456789";

/// A part of a template.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// A text, which is not empty.
    Text(String),
    /// The text of an argument.
    Value(Placeholder),
}

/// The argument whose text a placeholder has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Argument {
    /// The one at this place.
    At(usize),
    /// This field of the last one.
    Field(String),
}

/// A placeholder of a template.
#[derive(Clone, Debug, PartialEq)]
pub struct Placeholder {
    /// Its argument.
    pub argument: Argument,
    /// How it writes the argument.
    pub spec: Spec,
}

/// What the specifiers of a placeholder say: `[[fill]align][+][#][0][width][.precision][kind]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// What fills the width: a space when it is not given.
    pub fill: char,
    /// `<`, `^` or `>`.
    pub align: Option<char>,
    /// Whether a number that is not negative has a `+`.
    pub plus: bool,
    /// Whether a number in another radix starts with `0x`, `0o` or `0b`.
    pub prefix: bool,
    /// Whether zeros after the sign fill the width of a number.
    pub zeros: bool,
    /// The least characters that the text has. A number of a program, as the template can write one of any length.
    pub width: f64,
    /// The decimals of a number, or the most characters of another text.
    pub precision: Option<f64>,
    /// One of [`NUMBER_KINDS`] or `?`.
    pub kind: Option<char>,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            fill: ' ',
            align: None,
            plus: false,
            prefix: false,
            zeros: false,
            width: 0.0,
            precision: None,
            kind: None,
        }
    }
}

/// Why a text is not a template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invalid {
    /// A brace without its pair, at this byte.
    Brace(usize),
    /// Specifiers that are not of the grammar, at these bytes.
    Spec(Range<usize>),
}

/// What is left to read of the specifiers of a placeholder.
struct Reader<'t>(&'t str);

impl Reader<'_> {
    /// The next character, when it is one of `wanted`.
    fn take(&mut self, wanted: &str) -> Option<char> {
        let first = self.0.chars().next().filter(|c| wanted.contains(*c))?;
        self.0 = &self.0[first.len_utf8()..];
        Some(first)
    }

    /// The character before an alignment.
    fn fill(&mut self) -> Option<char> {
        let mut points = self.0.chars();
        let fill = points.next()?;
        points.next().filter(|c| ALIGNMENTS.contains(*c))?;
        self.0 = &self.0[fill.len_utf8()..];
        Some(fill)
    }

    /// The next number.
    fn number(&mut self) -> Option<f64> {
        let digits = self.0.len() - after_digits(self.0).len();
        let (number, rest) = self.0.split_at(digits);
        self.0 = rest;
        number.parse().ok()
    }
}

/// `text` without the digits it starts with.
fn after_digits(text: &str) -> &str {
    text.trim_start_matches(|c| DIGITS.contains(c))
}

/// What the specifiers `text` say; none for a text that is not specifiers.
fn spec_of(text: &str) -> Option<Spec> {
    let mut reader = Reader(text);
    let fill = reader.fill().unwrap_or(' ');
    let align = reader.take(ALIGNMENTS);
    let plus = reader.take("+").is_some();
    let prefix = reader.take("#").is_some();
    let zeros = reader.take("0").is_some();
    let width = reader.number().unwrap_or_default();
    let precision = match reader.take(".") {
        Some(_) => Some(reader.number()?),
        None => None,
    };
    let kind = reader.take(NUMBER_KINDS).or_else(|| reader.take(&DEBUG.to_string()));
    reader.0.is_empty().then_some(Spec { fill, align, plus, prefix, zeros, width, precision, kind })
}

/// The parts of `template`, in order.
///
/// # Errors
///
/// What is wrong with a text that is not a template.
pub fn parts(template: &str) -> Result<Vec<Part>, Invalid> {
    let mut out = Vec::new();
    let mut text = String::new();
    let (mut from, mut next) = (0, 0);
    while let Some(found) = template[from..].find(['{', '}']) {
        let at = from + found;
        text.push_str(&template[from..at]);
        let (brace, after) = template[at..].split_at(1);
        if after.starts_with(brace) {
            text.push_str(brace);
            from = at + 2;
            continue;
        }
        let length = after.find('}').filter(|_| brace == "{").ok_or(Invalid::Brace(at))?;
        let inside = &after[..length];
        let (name, spec) = inside.split_once(':').unwrap_or((inside, ""));
        let end = at + 1 + length;
        let spec = spec_of(spec).ok_or(Invalid::Spec(end - spec.len()..end))?;
        let argument = if name.is_empty() {
            next += 1;
            Argument::At(next - 1)
        } else if after_digits(name).is_empty() {
            // No call has as many arguments as a number that does not fit.
            Argument::At(name.parse().unwrap_or(usize::MAX))
        } else {
            Argument::Field(name.to_owned())
        };
        if !text.is_empty() {
            out.push(Part::Text(std::mem::take(&mut text)));
        }
        out.push(Part::Value(Placeholder { argument, spec }));
        from = end + 1;
    }
    text.push_str(&template[from..]);
    if !text.is_empty() {
        out.push(Part::Text(text));
    }
    Ok(out)
}
