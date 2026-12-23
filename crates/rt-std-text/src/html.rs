//! The references of HTML in a text: `&amp;`, `&#233;`, `&#xE9;`. They are read as the tokenizer of the HTML standard
//! reads them in its data state (section 13.2.5.72 and on).

/// Each name of a reference, with its `;` when it has one, and its code points, in the order of the bytes of the names.
const NAMES: &str = include_str!("../data/html-references.txt");

/// The bytes of the longest name, `CounterClockwiseContourIntegral;`.
const LONGEST_NAME: usize = 32;

/// The first of the code points that a number gives by the bytes of Windows-1252.
const FIRST_OF_WINDOWS: u32 = 0x80;

/// The code points of the bytes from 0x80 to 0x9F of Windows-1252; the bytes without a character stay as they are.
const WINDOWS: [u32; 32] = [
    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D,
    0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D,
    0x017E, 0x0178,
];

/// The code points of the reference `name`, written in hexadecimal.
fn named(name: &[u8]) -> Option<&'static str> {
    let bytes = NAMES.as_bytes();
    let (mut low, mut high) = (0, bytes.len());
    while low < high {
        let middle = low.midpoint(high);
        let start = bytes[..middle].iter().rposition(|b| *b == b'\n').map_or(0, |at| at + 1);
        let end = bytes[middle..].iter().position(|b| *b == b'\n').map_or(bytes.len(), |at| middle + at);
        let (found, points) = NAMES[start..end].split_once(' ')?;
        match found.as_bytes().cmp(name) {
            std::cmp::Ordering::Equal => return Some(points),
            std::cmp::Ordering::Less => low = end + 1,
            std::cmp::Ordering::Greater => high = start,
        }
    }
    None
}

/// The reference by name at the start of `text`, which follows a `&`: its characters and its bytes.
fn by_name(text: &[u8]) -> Option<(String, usize)> {
    let letters = text.iter().take(LONGEST_NAME).take_while(|b| b.is_ascii_alphanumeric()).count();
    let longest = letters + usize::from(text.get(letters) == Some(&b';'));
    let (points, length) = (2..=longest).rev().find_map(|length| Some((named(&text[..length])?, length)))?;
    let characters = points.split(' ').filter_map(|point| char::from_u32(u32::from_str_radix(point, 16).ok()?));
    Some((characters.collect(), length))
}

/// The character that the number of a reference stands for.
fn of_number(number: u32) -> char {
    let point = match number {
        FIRST_OF_WINDOWS..=0x9F => WINDOWS[(number - FIRST_OF_WINDOWS) as usize],
        _ => number,
    };
    // A surrogate and a number past the last code point have none.
    char::from_u32(point).filter(|c| *c != '\0').unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// The reference by number at the start of `text`, which follows a `&#`: its character and its bytes.
fn by_number(text: &[u8]) -> Option<(String, usize)> {
    let is_hexadecimal = matches!(text.first(), Some(b'x' | b'X'));
    let (radix, start) = if is_hexadecimal { (16, 1) } else { (10, 0) };
    let digits = text[start..].iter().map_while(|b| char::from(*b).to_digit(radix));
    let mut length = start;
    let mut number: u32 = 0;
    for digit in digits {
        // A number past the last code point is the same character, however large it is.
        number = number.saturating_mul(radix).saturating_add(digit);
        length += 1;
    }
    let ends = usize::from(text.get(length) == Some(&b';'));
    (length > start).then(|| (of_number(number).to_string(), length + ends))
}

/// `text`, in WTF-8, with the character of each reference in its place. What is not a reference stays as it is.
#[must_use]
pub fn unescape(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.iter().position(|b| *b == b'&') {
        let (before, after) = (&rest[..at], &rest[at + 1..]);
        out.extend_from_slice(before);
        let found = match after.strip_prefix(b"#") {
            Some(number) => by_number(number).map(|(character, length)| (character, length + 1)),
            None => by_name(after),
        };
        let length = if let Some((characters, length)) = found {
            out.extend_from_slice(characters.as_bytes());
            length
        } else {
            out.push(b'&');
            0
        };
        rest = &after[length..];
    }
    out.extend_from_slice(rest);
    out
}
