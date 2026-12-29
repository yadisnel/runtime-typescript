//! crates: rt-abi, rt-tz, rtc-analysis, rtc-codegen-common, rtc-codegen-cranelift, rtc-codegen-harness, rtc-ir, rtc-lower, rtc-resolve, rtc-types
//! `csv` of `rt:encoding` (027 FR-001, FR-003, T008): `fuzz/programs/csv.ts`, compiled once in the process, gives the rows
//! that the model of this file finds in any text, and the same ones after it writes them.

#[path = "../programs/compiled.rs"]
mod compiled;

use compiled::compiled;
use rtc_codegen_harness::Program;

const REFUSED: &str = "ERR_CSV";
/// How many columns the program has.
const COLUMNS: usize = 2;

#[derive(Clone, Copy)]
struct Form {
    delimiter: char,
    quote: char,
    trims: bool,
}

/// The white space of `String.prototype.trim`.
fn is_space(unit: char) -> bool {
    unit == '\u{feff}' || (unit.is_whitespace() && unit != '\u{85}')
}

/// A row, or `None` for a line with nothing, and what is after it.
type Line<'t> = (Option<Vec<String>>, &'t [char]);

/// The first line of a text; an error when it is not of RFC 4180.
fn line(text: &[char], form: Form) -> Result<Line<'_>, ()> {
    let mut fields = Vec::new();
    let mut rest = text;
    loop {
        let (field, is_bare, after) = field(rest, form)?;
        fields.push(field);
        rest = match after {
            [unit, after @ ..] if *unit == form.delimiter => after,
            _ => {
                let is_blank = is_bare && fields.len() == 1 && fields[0].is_empty();
                let after = match after {
                    ['\r', '\n', after @ ..] | [_, after @ ..] => after,
                    [] => &[],
                };
                return Ok(((!is_blank).then_some(fields), after));
            }
        };
    }
}

fn field(text: &[char], form: Form) -> Result<(String, bool, &[char]), ()> {
    let ends = |unit: char| unit == form.delimiter || matches!(unit, '\r' | '\n');
    let skip = |text: &[char]| if form.trims { text.iter().take_while(|unit| matches!(unit, ' ' | '\t')).count() } else { 0 };
    let start = &text[skip(text)..];
    if start.first() != Some(&form.quote) {
        let (inside, after) = text.split_at(text.iter().position(|unit| ends(*unit)).unwrap_or(text.len()));
        let field: String = inside.iter().collect();
        let field = if form.trims { field.trim_matches(is_space).to_owned() } else { field };
        return if inside.contains(&form.quote) { Err(()) } else { Ok((field, true, after)) };
    }
    let mut field = String::new();
    let mut rest = &start[1..];
    loop {
        match rest {
            [] => return Err(()),
            [first, second, after @ ..] if *first == form.quote && *second == form.quote => {
                field.push(form.quote);
                rest = after;
            }
            [first, after @ ..] if *first == form.quote => {
                let after = &after[skip(after)..];
                return if after.first().is_none_or(|unit| ends(*unit)) { Ok((field, false, after)) } else { Err(()) };
            }
            [first, after @ ..] => {
                field.push(*first);
                rest = after;
            }
        }
    }
}

/// What the program has to say of `text`.
fn expected(text: &str, form: Form) -> Result<String, ()> {
    let text: Vec<char> = text.strip_prefix('\u{feff}').unwrap_or(text).chars().collect();
    let mut rest = &text[..];
    let mut out = Vec::new();
    while !rest.is_empty() {
        let (row, after) = line(rest, form)?;
        rest = after;
        let Some(row) = row else { continue };
        if row.len() != COLUMNS {
            return Err(());
        }
        out.push(row.iter().map(|field| format!("{}:{field}", field.encode_utf16().count())).collect::<String>());
    }
    Ok(out.join("\n"))
}

thread_local! {
    /// The process has one program, on the thread that fuzzes.
    static COMPILED: Program = compiled(include_str!("../programs/csv.ts"));
}

/// Compiles the program.
pub fn prepare() {
    COMPILED.with(|_| ());
}

/// Checks the input: the delimiter, the quote and the trimming in the first byte, and the text.
pub fn fuzz(data: &[u8]) {
    let Some((form, text)) = data.split_first() else { return };
    let form = Form {
        delimiter: if form & 1 == 0 { ',' } else { ';' },
        quote: if form & 2 == 0 { '"' } else { '\'' },
        trims: form & 4 != 0,
    };
    let text = String::from_utf8_lossy(text);
    let options: String = [form.delimiter, form.quote, if form.trims { 't' } else { '-' }].iter().collect();
    let expected = expected(&text, form).unwrap_or_else(|()| REFUSED.to_owned());
    COMPILED.with(|program| assert_eq!(program.call_with("fuzz", [&options, &text]), expected));
}
