//! The templates of `format` (025 FR-002): their placeholders, `{argument:specifiers}`. `std/text/spec.ts` reads those
//! of a template that is known only when the program runs.

use std::ops::Range;

/// The kinds that write a number in another way: hexadecimal, octal, binary and with an exponent.
pub const NUMBER_KINDS: &str = "xXobe";
/// The kind that writes a value as in the code of a program.
const DEBUG: char = '?';
const ALIGNMENTS: [char; 3] = ['<', '^', '>'];

/// The argument whose text a placeholder has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Argument {
    /// The one at this place.
    At(usize),
    /// This field of the last one.
    Field(String),
}

/// A placeholder of a template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placeholder {
    /// Its argument.
    pub argument: Argument,
    /// Its kind, when it has one.
    pub kind: Option<char>,
}

/// Why a text is not a template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invalid {
    /// A brace without its pair, at this byte.
    Brace(usize),
    /// Specifiers that are not of the grammar, at these bytes.
    Spec(Range<usize>),
}

/// `text` without the digits it starts with.
fn after_digits(text: &str) -> &str {
    text.trim_start_matches(|c: char| c.is_ascii_digit())
}

/// `text` without `mark`, when it starts with it.
fn without(text: &str, mark: char) -> &str {
    text.strip_prefix(mark).unwrap_or(text)
}

/// The kind of the specifiers `spec`, `[[fill]align][+][#][0][width][.precision][kind]`, empty when they have
/// none; `None` for a text that is not specifiers.
fn kind_of(spec: &str) -> Option<&str> {
    let mut points = spec.chars();
    let filled = points.next().is_some() && points.next().is_some_and(|c| ALIGNMENTS.contains(&c));
    let mut rest = if filled { points.as_str() } else { without_alignment(spec) };
    rest = after_digits(without(without(rest, '+'), '#'));
    if let Some(precision) = rest.strip_prefix('.') {
        rest = after_digits(precision);
        if rest.len() == precision.len() {
            return None;
        }
    }
    let mut points = rest.chars();
    match (points.next(), points.next()) {
        (Some(kind), None) => (kind == DEBUG || NUMBER_KINDS.contains(kind)).then_some(rest),
        (first, _) => first.is_none().then_some(rest),
    }
}

fn without_alignment(spec: &str) -> &str {
    spec.strip_prefix(ALIGNMENTS).unwrap_or(spec)
}

/// The placeholders of `template`, in order.
///
/// # Errors
///
/// What is wrong with a text that is not a template.
pub fn placeholders(template: &str) -> Result<Vec<Placeholder>, Invalid> {
    let mut out = Vec::new();
    let (mut from, mut next) = (0, 0);
    while let Some(found) = template[from..].find(['{', '}']) {
        let at = from + found;
        let (brace, after) = template[at..].split_at(1);
        if after.starts_with(brace) {
            from = at + 2;
            continue;
        }
        let length = after.find('}').filter(|_| brace == "{").ok_or(Invalid::Brace(at))?;
        let inside = &after[..length];
        let (name, spec) = inside.split_once(':').unwrap_or((inside, ""));
        let end = at + 1 + length;
        let kind = kind_of(spec).ok_or(Invalid::Spec(end - spec.len()..end))?.chars().next();
        let argument = if name.is_empty() {
            next += 1;
            Argument::At(next - 1)
        } else if after_digits(name).is_empty() {
            // No call has as many arguments as a number that does not fit.
            Argument::At(name.parse().unwrap_or(usize::MAX))
        } else {
            Argument::Field(name.to_owned())
        };
        out.push(Placeholder { argument, kind });
        from = end + 1;
    }
    Ok(out)
}
