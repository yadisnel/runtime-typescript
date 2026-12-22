//! The columns a character takes in a terminal, to place the carets (016 FR-002): two for the wide characters of East
//! Asia and the pictographs, none for combining marks and joiners, one for any other. The ranges are those of Unicode's
//! `EastAsianWidth.txt` (`W` and `F`) and of the marks (`Mn`, `Me`) of the scripts source files carry, joined where
//! only unassigned characters separate them.

/// Ranges of characters that take two columns, in order.
const WIDE: [(char, char); 20] = [
    ('\u{1100}', '\u{115f}'),
    ('\u{231a}', '\u{231b}'),
    ('\u{23e9}', '\u{23ec}'),
    ('\u{2e80}', '\u{303e}'),
    ('\u{3041}', '\u{33ff}'),
    ('\u{3400}', '\u{4dbf}'),
    ('\u{4e00}', '\u{a4cf}'),
    ('\u{a960}', '\u{a97c}'),
    ('\u{ac00}', '\u{d7a3}'),
    ('\u{f900}', '\u{faff}'),
    ('\u{fe30}', '\u{fe6f}'),
    ('\u{ff01}', '\u{ff60}'),
    ('\u{ffe0}', '\u{ffe6}'),
    ('\u{1f300}', '\u{1f320}'),
    ('\u{1f32d}', '\u{1f335}'),
    ('\u{1f337}', '\u{1f37c}'),
    ('\u{1f37e}', '\u{1f64f}'),
    ('\u{1f680}', '\u{1f6fc}'),
    ('\u{1f90c}', '\u{1faf8}'),
    ('\u{20000}', '\u{3fffd}'),
];

/// Ranges of characters that take no column, in order.
const NONE: [(char, char); 9] = [
    ('\u{0300}', '\u{036f}'),
    ('\u{0483}', '\u{0489}'),
    ('\u{0591}', '\u{05bd}'),
    ('\u{064b}', '\u{065f}'),
    ('\u{1ab0}', '\u{1ace}'),
    ('\u{1dc0}', '\u{1dff}'),
    ('\u{200b}', '\u{200f}'),
    ('\u{20d0}', '\u{20f0}'),
    ('\u{fe00}', '\u{fe0f}'),
];

/// The columns a tab takes.
const TAB: usize = 4;

/// The columns `text` takes, a tab as four spaces.
pub(crate) fn columns(text: &str) -> usize {
    text.chars().map(of_char).sum()
}

fn of_char(c: char) -> usize {
    if c.is_ascii() {
        return if c == '\t' { TAB } else { 1 };
    }
    let inside = |ranges: &[(char, char)]| {
        let after = ranges.partition_point(|(first, _)| *first <= c);
        after > 0 && c <= ranges[after - 1].1
    };
    if inside(&NONE) {
        0
    } else if inside(&WIDE) {
        2
    } else {
        1
    }
}

/// `text` as it is printed: each tab as spaces, and control characters, which could move the cursor or change the
/// terminal, as `\u{fffd}`.
pub(crate) fn printable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\t' => out.push_str("    "),
            c if c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') => {
                out.push('\u{fffd}');
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{columns, printable};

    #[test]
    fn a_wide_character_takes_two_columns_and_a_mark_none() {
        assert_eq!(columns("ab"), 2);
        assert_eq!(columns("\tx"), 5);
        assert_eq!(columns("é"), 1);
        assert_eq!(columns("e\u{301}"), 1);
        assert_eq!(columns("日本"), 4);
        assert_eq!(columns("한"), 2);
        assert_eq!(columns("🚀"), 2);
        assert_eq!(columns("€"), 1);
    }

    #[test]
    fn a_control_character_is_printed_as_a_replacement() {
        assert_eq!(printable("\ta\u{1b}[31m\u{202e}b"), "    a\u{fffd}[31m\u{fffd}b");
        assert_eq!(columns("\u{1b}"), 1);
    }
}
