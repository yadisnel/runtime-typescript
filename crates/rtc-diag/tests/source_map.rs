//! Positions of 006 FR-004: lines and UTF-16 columns from 1, LF, CRLF and CR as one break each, offsets from the first
//! byte after a byte order mark.

use rtc_diag::source_map::{LineIndex, Position};

fn at(text: &str, offset: u32) -> (u32, u32) {
    let Position { line, column } = LineIndex::new(text).position(offset);
    (line, column)
}

#[test]
fn lines_and_utf16_columns_count_from_one() {
    assert_eq!(at("abc", 0), (1, 1));
    assert_eq!(at("abc", 2), (1, 3));
    assert_eq!(at("a\nb", 2), (2, 1));
    assert_eq!(at("a\r\nb", 3), (2, 1));
    assert_eq!(at("a\rb", 2), (2, 1));
    assert_eq!(at("a\n\nb", 3), (3, 1));
    // An astral character is two UTF-16 units, a two-byte one is one.
    assert_eq!(at("😀x", 4), (1, 3));
    assert_eq!(at("éx", 2), (1, 2));
}

#[test]
fn a_position_inside_crlf_or_past_the_end_stays_on_its_line() {
    assert_eq!(at("a\r\nb", 2), (1, 3), "between CR and LF");
    assert_eq!(at("ab", 10), (1, 3), "past the end");
    assert_eq!(at("😀", 1), (1, 1), "inside a character");
}

#[test]
fn a_byte_order_mark_is_not_counted() {
    let index = LineIndex::new("\u{feff}let x");
    assert_eq!(index.text(), "let x");
    assert_eq!(index.position(4), Position { line: 1, column: 5 });
}

/// xorshift64*: the same sequence on every run.
fn next(state: &mut u64) -> u64 {
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    state.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// The position of `offset` by walking the text: the reference for the index.
fn walk(text: &str, offset: usize) -> (u32, u32) {
    let (mut line, mut column) = (1, 1);
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if i >= offset {
            break;
        }
        match c {
            // The CR of a CRLF is a column of its line; the LF breaks it.
            '\r' if chars.peek().is_some_and(|&(_, d)| d == '\n') => column += 1,
            '\r' | '\n' => {
                line += 1;
                column = 1;
            }
            _ => column += u32::try_from(c.len_utf16()).expect("small"),
        }
    }
    (line, column)
}

#[test]
fn random_texts_match_a_walk_of_the_text() {
    let pieces = ["a", "\n", "\r", "\r\n", "é", "😀", "\u{2028}", " "];
    let mut state = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..2000 {
        let len = usize::try_from(next(&mut state) % 40).expect("small");
        let text: String = (0..len).map(|_| pieces[usize::try_from(next(&mut state) % 8).expect("small")]).collect();
        let index = LineIndex::new(&text);
        for (offset, _) in text.char_indices().chain([(text.len(), ' ')]) {
            let position = index.position(u32::try_from(offset).expect("small"));
            assert_eq!((position.line, position.column), walk(&text, offset), "{text:?} at {offset}");
            // Between the CR and the LF of a CRLF the position is that of the CR.
            let inside = text[..offset].ends_with('\r') && text[offset..].starts_with('\n');
            let start = offset - usize::from(inside);
            assert_eq!(index.offset(position) as usize, start, "{text:?} at {offset}");
        }
    }
}
