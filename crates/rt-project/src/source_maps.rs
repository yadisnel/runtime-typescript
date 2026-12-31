//! The source maps of the modules of the browser. A build keeps them in the code of the server, which gives with them
//! the lines of the program to the errors that a browser sends. They are in no file that it serves.

use std::collections::HashMap;

use rt_json_core::go::write_string;
use rtc_client::{Code, Mapping};
use rtc_diag::source_map::LineIndex;

/// The digits of a source map, by their value.
const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// How many bits of a number each digit has.
const BITS: u32 = 5;
/// The bit of a digit that has others after it.
const MORE: u64 = 1 << BITS;

/// A file of the program.
pub(crate) struct Written<'a> {
    /// Its path, as the stacks of the server have it.
    pub name: String,
    pub text: &'a str,
}

/// The source maps of `modules`, as a JSON list. `written` gives a file by its
/// index, and `offset` the place in its text of a byte of what was compiled.
pub(crate) fn text<'a>(
    modules: &[Code],
    written: &dyn Fn(usize) -> Written<'a>,
    offset: &dyn Fn(usize, u32) -> u32,
) -> String {
    let mut out = String::from("[");
    for module in modules.iter().filter(|module| !module.mappings.is_empty()) {
        if out.len() > 1 {
            out.push(',');
        }
        one(module, written, offset, &mut out);
    }
    out.push(']');
    out
}

fn one<'a>(
    module: &Code,
    written: &dyn Fn(usize) -> Written<'a>,
    offset: &dyn Fn(usize, u32) -> u32,
    out: &mut String,
) {
    let mut sources: Vec<(String, LineIndex<'a>)> = Vec::new();
    let mut places: HashMap<usize, usize> = HashMap::new();
    let mut lines = Lines::default();
    for mapping in &module.mappings {
        let source = *places.entry(mapping.file).or_insert_with(|| {
            let Written { name, text } = written(mapping.file);
            sources.push((name, LineIndex::new(text)));
            sources.len() - 1
        });
        let at = sources[source].1.position(offset(mapping.file, mapping.offset));
        lines.add(mapping, [number(source), at.line - 1, at.column - 1]);
    }
    out.push_str("{\"version\":3,\"file\":");
    write_string(&module.name, out);
    out.push_str(",\"sources\":[");
    for (position, (name, _)) in sources.iter().enumerate() {
        if position > 0 {
            out.push(',');
        }
        write_string(name, out);
    }
    out.push_str("],\"names\":[],\"mappings\":\"");
    out.push_str(&lines.text);
    out.push_str("\"}");
}

fn number(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

/// The mappings of a module: the segments of each line, whose numbers are what they add to those of the one before.
#[derive(Default)]
struct Lines {
    text: String,
    line: u32,
    /// The column of the last segment of the line, none for the first.
    column: Option<u32>,
    /// The file, the line and the column of the last place.
    place: [u32; 3],
}

impl Lines {
    fn add(&mut self, at: &Mapping, place: [u32; 3]) {
        while self.line < at.line {
            self.text.push(';');
            self.line += 1;
            self.column = None;
        }
        // The code goes on in the same place.
        if self.column.is_some() && place == self.place {
            return;
        }
        if self.column.is_some() {
            self.text.push(',');
        }
        digits(i64::from(at.column) - i64::from(self.column.unwrap_or(0)), &mut self.text);
        for (new, old) in place.into_iter().zip(self.place) {
            digits(i64::from(new) - i64::from(old), &mut self.text);
        }
        self.column = Some(at.column);
        self.place = place;
    }
}

/// Writes `value`, with its sign in the last bit and the digits with the least first.
fn digits(value: i64, out: &mut String) {
    let mut left = value.unsigned_abs() << 1 | u64::from(value < 0);
    loop {
        let digit = left % MORE;
        left >>= BITS;
        let digit = if left > 0 { digit | MORE } else { digit };
        out.push(char::from(DIGITS[usize::try_from(digit).unwrap_or(0)]));
        if left == 0 {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_has_its_sign_in_the_last_bit() {
        let of = |value| {
            let mut out = String::new();
            digits(value, &mut out);
            out
        };
        assert_eq!([0, 1, -1, 15, 16, -16, 1000].map(of), ["A", "C", "D", "e", "gB", "hB", "w+B"]);
    }

    #[test]
    fn each_module_with_code_of_the_program_has_its_map() {
        let at = |line, column, file, offset| Mapping { line, column, file, offset };
        let code = |name: &str, mappings| Code { name: name.to_owned(), mappings, ..Code::default() };
        let modules = [
            code("rt.1.js", Vec::new()),
            code("a.2.js", vec![at(0, 0, 4, 0), at(0, 5, 4, 0), at(0, 9, 7, 3), at(2, 1, 4, 2)]),
        ];
        let written = |file| match file {
            4 => Written { name: "src/a.tsx".to_owned(), text: "a\nb" },
            _ => Written { name: "src/\"b\".tsx".to_owned(), text: "\u{e9}\nab" },
        };
        let expected = concat!(
            r#"[{"version":3,"file":"a.2.js","sources":["src/a.tsx","src/\"b\".tsx"],"names":[],"#,
            r#""mappings":"AAAA,SCCA;;CDAA"}]"#
        );
        assert_eq!(text(&modules, &written, &|_, offset| offset), expected);
    }
}
