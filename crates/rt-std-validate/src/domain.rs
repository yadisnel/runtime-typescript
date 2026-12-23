//! The names of a host in a URL: a domain or an IPv4 address in any of the forms that the WHATWG URL standard reads.

/// The bytes of ASCII that no domain has once its escapes are read, besides the controls and the space.
const FORBIDDEN: &[u8] = b"#/:<>?@[\\]^|%";
/// The characters that IDNA reads as a dot (UTS #46).
const DOTS: [char; 4] = ['.', '\u{3002}', '\u{FF0E}', '\u{FF61}'];

/// Whether `text` is the name of a host.
pub(crate) fn is_domain(text: &str) -> bool {
    let points = || Decoded { rest: text.as_bytes() };
    if text.is_empty() || !points().all(|point| point.is_some_and(is_allowed)) {
        return false;
    }
    let mut labels = Labels::default();
    for point in points().flatten() {
        labels.add(point);
    }
    labels.are_a_name()
}

/// Whether a domain has `c`. The tables of IDNA are not asked: a character of any script is taken.
fn is_allowed(c: char) -> bool {
    if c.is_ascii() {
        return !c.is_ascii_control() && c != ' ' && !u8::try_from(c).is_ok_and(|byte| FORBIDDEN.contains(&byte));
    }
    let point = u32::from(c);
    let is_private = matches!(point, 0xE000..=0xF8FF | 0xF_0000..);
    let is_none = point & 0xFFFE == 0xFFFE || matches!(point, 0xFDD0..=0xFDEF | 0xFFFD);
    !c.is_control() && !c.is_whitespace() && !is_private && !is_none
}

/// The characters of a text with its escapes read; none where the bytes are not UTF-8.
struct Decoded<'t> {
    rest: &'t [u8],
}

impl Decoded<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (first, tail) = self.rest.split_first()?;
        self.rest = tail;
        if *first == b'%'
            && let Some((digits, after)) = tail.split_at_checked(2)
            && let Some(byte) = hexadecimal(digits)
        {
            self.rest = after;
            return Some(byte);
        }
        Some(*first)
    }
}

impl Iterator for Decoded<'_> {
    type Item = Option<char>;

    fn next(&mut self) -> Option<Option<char>> {
        let first = self.byte()?;
        let size = match first {
            0..0x80 => 1,
            0xC0..0xE0 => 2,
            0xE0..0xF0 => 3,
            _ => 4,
        };
        let mut bytes = [first, 0, 0, 0];
        for byte in &mut bytes[1..size] {
            *byte = self.byte().unwrap_or_default();
        }
        let text = std::str::from_utf8(&bytes[..size]).ok();
        Some(text.and_then(|text| text.chars().next()))
    }
}

fn hexadecimal(digits: &[u8]) -> Option<u8> {
    let text = std::str::from_utf8(digits).ok().filter(|_| digits.iter().all(u8::is_ascii_hexdigit))?;
    u8::from_str_radix(text, 16).ok()
}

/// What a walk of the characters of a domain says of its labels.
#[derive(Default)]
struct Labels {
    /// How many labels ended with a dot.
    ended: usize,
    current: Number,
    /// The last four labels that ended, the last one first.
    before: [Number; 4],
}

impl Labels {
    fn add(&mut self, c: char) {
        if DOTS.contains(&c) {
            self.before.rotate_right(1);
            self.before[0] = std::mem::take(&mut self.current);
            self.ended += 1;
        } else {
            self.current.add(c);
        }
    }

    /// Whether the labels are a domain, or the address that a last label of digits says they are.
    fn are_a_name(mut self) -> bool {
        if self.current.size == 0 && self.ended > 0 {
            // A dot at the end is the root.
            self.ended -= 1;
            self.current = self.before[0];
            self.before.rotate_left(1);
        }
        if !self.current.is_last_of_address() {
            return true;
        }
        let Some(others) = self.before.get(..self.ended).filter(|others| others.len() < 4) else { return false };
        let is_byte = |part: &Number| part.value().is_some_and(|value| value < 256);
        let room = 1_u64 << (8 * (4 - others.len()));
        others.iter().all(is_byte) && self.current.value().is_some_and(|value| value < room)
    }
}

/// A label read as a number of an IPv4 address: `0x` starts a hexadecimal one and `0` an octal one.
#[derive(Clone, Copy)]
struct Number {
    size: usize,
    starts_with_zero: bool,
    is_hexadecimal: bool,
    /// Its value in each base, while all its characters are digits of it.
    decimal: Option<u64>,
    octal: Option<u64>,
    hexadecimal: Option<u64>,
}

impl Default for Number {
    fn default() -> Self {
        let none_yet = Some(0);
        let (decimal, octal, hexadecimal) = (none_yet, none_yet, none_yet);
        Self { size: 0, starts_with_zero: false, is_hexadecimal: false, decimal, octal, hexadecimal }
    }
}

/// `value` with the digit `c` of `base` after it.
fn followed(value: Option<u64>, c: char, base: u32) -> Option<u64> {
    let digit = c.to_digit(base)?;
    Some(value?.saturating_mul(u64::from(base)).saturating_add(u64::from(digit)))
}

impl Number {
    fn add(&mut self, c: char) {
        let place = self.size;
        self.size += 1;
        self.starts_with_zero |= place == 0 && c == '0';
        self.decimal = followed(self.decimal, c, 10);
        self.octal = followed(self.octal, c, 8);
        if place == 1 && self.starts_with_zero && matches!(c, 'x' | 'X') {
            self.is_hexadecimal = true;
        } else {
            self.hexadecimal = followed(self.hexadecimal, c, 16);
        }
    }

    /// Whether a host whose last label this is has to be an address.
    fn is_last_of_address(&self) -> bool {
        self.size > 0 && (self.decimal.is_some() || (self.is_hexadecimal && self.hexadecimal.is_some()))
    }

    fn value(&self) -> Option<u64> {
        match self.size {
            0 => None,
            _ if self.is_hexadecimal => self.hexadecimal,
            1 => self.decimal,
            _ if self.starts_with_zero => self.octal,
            _ => self.decimal,
        }
    }
}
