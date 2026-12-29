//! The writer that the encoders generated for each type drive. It gives the text of `JSON.stringify`.

use crate::string::write_string;

/// Writes a number as `JSON.stringify`: the shortest digits that read back the same, and `null` when it is not finite.
pub fn write_f64(out: &mut Vec<u8>, x: f64) {
    if let Some(integer) = small_integer(x) {
        write_integer(out, x < 0.0, integer);
    } else if x.is_finite() {
        out.extend_from_slice(rt_jsnum::number::to_string(x).as_bytes());
    } else {
        out.extend_from_slice(b"null");
    }
}

/// The magnitude of an integer under 2^53, which has all its digits in `JSON.stringify`.
fn small_integer(x: f64) -> Option<u64> {
    const FRACTION: u32 = f64::MANTISSA_DIGITS - 1;
    if x == 0.0 {
        return Some(0);
    }
    let bits = x.to_bits();
    let exponent = bits >> FRACTION & 0x7ff;
    // How many bits of the mantissa are after the point.
    let shift = 1075u64.checked_sub(exponent).filter(|&shift| shift <= FRACTION.into())?;
    let mantissa = bits & ((1 << FRACTION) - 1) | 1 << FRACTION;
    (mantissa.trailing_zeros() >= u32::try_from(shift).ok()?).then_some(mantissa >> shift)
}

/// Writes every digit of an integer.
pub fn write_integer(out: &mut Vec<u8>, negative: bool, magnitude: u64) {
    /// The digits of `u64::MAX`.
    const LONGEST: usize = 20;
    let mut digits = [b'0'; LONGEST];
    let mut start = LONGEST;
    let mut rest = magnitude;
    while rest > 0 || start == LONGEST {
        start -= 1;
        digits[start] += (rest % 10).to_le_bytes()[0];
        rest /= 10;
    }
    if negative {
        out.push(b'-');
    }
    out.extend_from_slice(&digits[start..]);
}

/// The JSON `text`, which is in one line without spaces, with a line for each entry as [`Writer::indented`] writes them.
#[must_use]
pub fn indented(text: &[u8], indent: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 2);
    let line = |out: &mut Vec<u8>, depth: usize| {
        out.push(b'\n');
        (0..depth).for_each(|_| out.extend_from_slice(indent));
    };
    let (mut depth, mut in_string, mut at) = (0_usize, false, 0);
    while let Some(&byte) = text.get(at) {
        at += 1;
        if in_string {
            let len = if byte == b'\\' { 2 } else { 1 };
            out.extend_from_slice(&text[at - 1..(at - 1 + len).min(text.len())]);
            (at, in_string) = (at - 1 + len, byte != b'"');
            continue;
        }
        match byte {
            b'[' | b'{' if text.get(at).is_some_and(|next| !matches!(next, b']' | b'}')) => {
                depth += 1;
                out.push(byte);
                line(&mut out, depth);
            }
            b'[' | b'{' => {
                // An empty container has no line of its own.
                out.push(byte);
                out.extend(text.get(at));
                at += 1;
            }
            b']' | b'}' => {
                depth = depth.saturating_sub(1);
                line(&mut out, depth);
                out.push(byte);
            }
            b',' => {
                out.push(byte);
                line(&mut out, depth);
            }
            b':' => out.extend_from_slice(b": "),
            _ => {
                in_string = byte == b'"';
                out.push(byte);
            }
        }
    }
    out
}

/// Writes one JSON value into a buffer, with the commas and the line breaks that it needs.
///
/// An encoder calls [`Writer::array`] or [`Writer::object`], then a method for each value (after [`Writer::key`] inside
/// an object), and [`Writer::end_array`] or [`Writer::end_object`].
#[derive(Clone, Debug, Default)]
pub struct Writer {
    out: Vec<u8>,
    /// What each level adds at the start of a line. Empty for a text in one line.
    indent: Vec<u8>,
    depth: usize,
    /// Whether the innermost container has an entry already.
    entries: bool,
    /// Whether a key waits for its value.
    after_key: bool,
}

impl Writer {
    /// A writer into `out`, after what it already has.
    pub fn new(out: Vec<u8>) -> Self {
        Self { out, ..Self::default() }
    }

    /// A writer that starts a line for each entry, with `indent` for each level. The caller applies the limit of ten
    /// characters of `JSON.stringify`.
    pub fn indented(out: Vec<u8>, indent: &[u8]) -> Self {
        Self { out, indent: indent.to_vec(), ..Self::default() }
    }

    /// The buffer with the text.
    pub fn finish(self) -> Vec<u8> {
        self.out
    }

    fn line(&mut self) {
        if self.indent.is_empty() {
            return;
        }
        self.out.push(b'\n');
        for _ in 0..self.depth {
            self.out.extend_from_slice(&self.indent);
        }
    }

    /// Starts an entry of the innermost container, or the value of a key.
    fn entry(&mut self) {
        if std::mem::take(&mut self.after_key) || self.depth == 0 {
            return;
        }
        if std::mem::replace(&mut self.entries, true) {
            self.out.push(b',');
        }
        self.line();
    }

    fn open(&mut self, bracket: u8) {
        self.entry();
        self.out.push(bracket);
        self.depth += 1;
        self.entries = false;
    }

    fn close(&mut self, bracket: u8) {
        self.depth = self.depth.saturating_sub(1);
        // The container that this one ends is an entry of the one outside.
        if std::mem::replace(&mut self.entries, true) {
            self.line();
        }
        self.out.push(bracket);
    }

    /// Starts an array.
    pub fn array(&mut self) {
        self.open(b'[');
    }

    /// Ends the array.
    pub fn end_array(&mut self) {
        self.close(b']');
    }

    /// Starts an object.
    pub fn object(&mut self) {
        self.open(b'{');
    }

    /// Ends the object.
    pub fn end_object(&mut self) {
        self.close(b'}');
    }

    /// Writes the key of the next value.
    pub fn key(&mut self, key: &[u8]) {
        self.entry();
        write_string(&mut self.out, key);
        self.out.extend_from_slice(if self.indent.is_empty() { b":" } else { b": " });
        self.after_key = true;
    }

    /// Writes `null`.
    pub fn null(&mut self) {
        self.entry();
        self.out.extend_from_slice(b"null");
    }

    /// Writes `true` or `false`.
    pub fn boolean(&mut self, value: bool) {
        self.entry();
        self.out.extend_from_slice(if value { b"true" } else { b"false" });
    }

    /// Writes a floating point number ([`write_f64`]).
    pub fn f64(&mut self, value: f64) {
        self.entry();
        write_f64(&mut self.out, value);
    }

    /// Writes every digit of an integer.
    pub fn i64(&mut self, value: i64) {
        self.entry();
        write_integer(&mut self.out, value < 0, value.unsigned_abs());
    }

    /// Writes every digit of an unsigned integer.
    pub fn u64(&mut self, value: u64) {
        self.entry();
        write_integer(&mut self.out, false, value);
    }

    /// Writes `text`, the text of a value.
    pub fn raw(&mut self, text: &[u8]) {
        self.entry();
        self.out.extend_from_slice(text);
    }

    /// Writes a string ([`write_string`]).
    pub fn string(&mut self, value: &[u8]) {
        self.entry();
        write_string(&mut self.out, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(mut w: Writer) -> String {
        w.object();
        w.key(b"a");
        w.array();
        w.i64(i64::MIN);
        w.u64(u64::MAX);
        w.f64(-0.0);
        w.f64(1e21);
        w.f64(f64::NAN);
        w.end_array();
        w.key(b"empty");
        w.array();
        w.end_array();
        w.key(b"o\n");
        w.object();
        w.end_object();
        w.key(b"last");
        w.object();
        w.key(b"");
        w.null();
        w.key(b"b");
        w.boolean(true);
        w.key(b"c");
        w.boolean(false);
        w.end_object();
        w.end_object();
        String::from_utf8(w.finish()).expect("UTF-8")
    }

    #[test]
    fn numbers_are_those_of_javascript() {
        let two_53 = 9_007_199_254_740_992.0;
        let mut all =
            vec![0.0, 1.0, 9.0, 10.0, 0.5, 1.5, 123_456_789.0, two_53 - 1.0, two_53, 2.0 * two_53, 1e20, 1e21, 1e-7];
        all.extend([f64::MAX, f64::MIN_POSITIVE, 5e-324, 0.1 + 0.2, 4_503_599_627_370_496.5, 4_503_599_627_370_497.0]);
        for x in all.iter().flat_map(|&x| [x, -x]) {
            let mut out = Vec::new();
            write_f64(&mut out, x);
            assert_eq!(String::from_utf8(out).expect("ASCII"), rt_jsnum::number::to_string(x));
        }
    }

    #[test]
    fn a_text_in_one_line() {
        let expected = concat!(
            r#"{"a":[-9223372036854775808,18446744073709551615,0,1e+21,null],"#,
            r#""empty":[],"o\n":{},"last":{"":null,"b":true,"c":false}}"#
        );
        assert_eq!(sample(Writer::new(Vec::new())), expected);
        assert_eq!(sample(Writer::new(b"data: ".to_vec())), format!("data: {expected}"));
    }

    #[test]
    fn an_indented_text() {
        let expected = "{\n--\"a\": [\n----1,\n----{\n------\"b\": []\n----}\n--],\n--\"c\": \"d\"\n}";
        let mut w = Writer::indented(Vec::new(), b"--");
        w.object();
        w.key(b"a");
        w.array();
        w.i64(1);
        w.object();
        w.key(b"b");
        w.array();
        w.end_array();
        w.end_object();
        w.end_array();
        w.key(b"c");
        w.string(b"d");
        w.end_object();
        assert_eq!(w.finish(), expected.as_bytes());
    }

    #[test]
    fn a_text_in_one_line_gets_the_lines_of_the_writer() {
        for indent in [&b" "[..], b"\t", b"\"[,"] {
            let (one_line, lines) = (sample(Writer::new(Vec::new())), sample(Writer::indented(Vec::new(), indent)));
            assert_eq!(String::from_utf8(indented(one_line.as_bytes(), indent)).expect("UTF-8"), lines);
        }
        for (text, expected) in [
            (r#""a\\""#, r#""a\\""#),
            (r#"["\"],:{","\\"]"#, "[\n-\"\\\"],:{\",\n-\"\\\\\"\n]"),
            ("[[[]]]", "[\n-[\n--[]\n-]\n]"),
            ("-1", "-1"),
        ] {
            assert_eq!(String::from_utf8(indented(text.as_bytes(), b"-")).expect("UTF-8"), expected);
        }
    }

    #[test]
    fn a_value_alone_has_no_separators() {
        let mut w = Writer::indented(Vec::new(), b"  ");
        w.string(b"x");
        assert_eq!(w.finish(), b"\"x\"");
    }
}
