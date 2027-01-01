//! Fonts whose parts are the same bytes again and again: a small file asks for more work than any font needs, and it is
//! refused.

use std::collections::BTreeSet;

use rt_font::{Font, FontError};

const TRUE_TYPE: &[u8] = include_bytes!("fonts/boxes.ttf");
const HEADER: usize = 12;
const RECORD: usize = 16;

fn put16(out: &mut Vec<u8>, values: &[usize]) {
    for value in values {
        out.extend_from_slice(&u16::try_from(*value).expect("it fits").to_be_bytes());
    }
}

fn put32(out: &mut Vec<u8>, value: usize) {
    out.extend_from_slice(&u32::try_from(value).expect("it fits").to_be_bytes());
}

fn tables() -> usize {
    usize::from(u16::from_be_bytes([TRUE_TYPE[4], TRUE_TYPE[5]]))
}

/// The font of the tests with `count` tables more, which are all `table`.
fn with(count: usize, table: &[u8], tag: impl Fn(usize) -> [u8; 4]) -> Vec<u8> {
    let own = tables();
    let added = RECORD * count;
    let mut out = TRUE_TYPE[..4].to_vec();
    put16(&mut out, &[own + count]);
    out.extend_from_slice(&TRUE_TYPE[6..HEADER]);
    for place in 0..own {
        let record = &TRUE_TYPE[HEADER + RECORD * place..][..RECORD];
        // The table that takes the place of one of the font comes after it.
        let place = u32::from_be_bytes([record[8], record[9], record[10], record[11]]) as usize;
        out.extend_from_slice(&record[..8]);
        put32(&mut out, place + added);
        out.extend_from_slice(&record[12..]);
    }
    for place in 0..count {
        out.extend_from_slice(&tag(place));
        put32(&mut out, 0);
        put32(&mut out, TRUE_TYPE.len() + added);
        put32(&mut out, table.len());
    }
    out.extend_from_slice(&TRUE_TYPE[HEADER + RECORD * own..]);
    out.extend_from_slice(table);
    out
}

/// What the font cut to a letter says when its table `tag` is `table`.
fn cut(tag: [u8; 4], table: &[u8]) -> Result<Font, FontError> {
    let font = Font::read(&with(1, table, |_| tag)).expect("its tables are there");
    font.subset(&BTreeSet::from(['a']))
}

fn numbered(place: usize) -> [u8; 4] {
    u32::try_from(place).expect("it fits").to_be_bytes()
}

#[test]
fn tables_with_the_same_bytes_are_not_copied_without_end() {
    let table = vec![0; 1 << 20];
    assert!(Font::read(&with(20, &table, numbered)).is_ok());
    assert_eq!(Font::read(&with(300, &table, numbered)).err(), Some(FontError::Broken(*b"sfnt")));
}

/// A WOFF with the tables that every font needs, and then `count` that are the same piece of zlib.
fn packed(count: usize, whole: usize, said: usize) -> Vec<u8> {
    let table = rt_deflate::zlib::compress(&vec![0; whole], 9);
    let needed = [*b"cmap", *b"head", *b"hhea", *b"hmtx", *b"maxp"];
    let mut out = b"wOFF\0\x01\0\0".to_vec();
    put32(&mut out, 0);
    put16(&mut out, &[needed.len() + count]);
    out.resize(44, 0);
    let at = 44 + 20 * (needed.len() + count);
    for tag in needed.into_iter().chain((0..count).map(numbered)) {
        let is_needed = needed.contains(&tag);
        out.extend_from_slice(&tag);
        put32(&mut out, at);
        put32(&mut out, if is_needed { 0 } else { table.len() });
        put32(&mut out, if is_needed { 0 } else { said });
        put32(&mut out, 0);
    }
    out.extend_from_slice(&table);
    out
}

#[test]
fn a_woff_does_not_unpack_the_same_bytes_without_end() {
    assert!(Font::read(&packed(20, 1 << 20, 1 << 20)).is_ok());
    assert_eq!(Font::read(&packed(300, 1 << 20, 1 << 20)).err(), Some(FontError::Broken(*b"wOFF")));
    assert_eq!(Font::read(&packed(1, 1 << 20, 1 << 19)).err(), Some(FontError::Broken(*b"wOFF")));
}

/// A list of `count` lookups that are the same one, with `count` parts that are the same one and cover nothing.
fn lookups(count: usize) -> Vec<u8> {
    let mut out = Vec::new();
    put16(&mut out, &[1, 0, 0, 0, 10]);
    put16(&mut out, &[count]);
    put16(&mut out, &vec![2 + 2 * count; count]);
    put16(&mut out, &[1, 0, count]);
    put16(&mut out, &vec![6 + 2 * count; count]);
    // The format 2, its coverage 8 bytes after its start, no value, and a list of no glyph.
    put16(&mut out, &[2, 8, 0, 0, 1, 0]);
    out
}

#[test]
fn the_same_lookup_is_not_read_without_end() {
    for tag in [*b"GSUB", *b"GPOS"] {
        assert!(cut(tag, &lookups(100)).is_ok());
        assert_eq!(cut(tag, &lookups(5000)).err(), Some(FontError::Broken(tag)));
    }
}

/// `count` glyphs with colours that are made of the same `count` layers.
fn layers(count: usize) -> Vec<u8> {
    let mut out = Vec::new();
    put16(&mut out, &[0, count]);
    put32(&mut out, 14);
    put32(&mut out, 14 + 6 * count);
    put16(&mut out, &[count]);
    for glyph in 0..count {
        put16(&mut out, &[glyph, 0, count]);
    }
    out.resize(out.len() + 4 * count, 0);
    out
}

#[test]
fn the_same_layers_are_not_read_without_end() {
    assert!(cut(*b"COLR", &layers(100)).is_ok());
    assert_eq!(cut(*b"COLR", &layers(10_000)).err(), Some(FontError::Broken(*b"COLR")));
}

/// `count` ligatures that are the same one, with `count` carets that are the same one.
fn carets(count: usize) -> Vec<u8> {
    let mut out = Vec::new();
    put16(&mut out, &[1, 3, 0, 0, 18, 0, 0]);
    let list = 4 + 2 * count;
    put32(&mut out, 18 + list + 2 + 2 * count + 2);
    put16(&mut out, &[0, count]);
    put16(&mut out, &vec![list; count]);
    put16(&mut out, &[count]);
    put16(&mut out, &vec![2 + 2 * count; count]);
    // A caret by its place, and a store without groups.
    put16(&mut out, &[1, 1, 0, 0, 0]);
    out
}

#[test]
fn the_same_caret_is_not_read_without_end() {
    assert!(cut(*b"GDEF", &carets(100)).is_ok());
    assert_eq!(cut(*b"GDEF", &carets(5000)).err(), Some(FontError::Broken(*b"GDEF")));
}

/// A map with the letter `a`, and `count` selectors that give the same `count` characters.
fn selectors(count: usize) -> Vec<u8> {
    let mut out = Vec::new();
    put16(&mut out, &[0, 2, 0, 5, 0, 32, 3, 1, 0, 20]);
    put16(&mut out, &[6, 12, 0, 97, 1, 2]);
    put16(&mut out, &[14]);
    let pairs = 10 + 11 * count;
    put32(&mut out, pairs + 4 + 5 * count);
    put32(&mut out, count);
    for _ in 0..count {
        out.extend_from_slice(&[0; 7]);
        put32(&mut out, pairs);
    }
    put32(&mut out, count);
    out.resize(out.len() + 5 * count, 0);
    out
}

#[test]
fn the_same_characters_of_a_selector_are_not_read_without_end() {
    assert!(cut(*b"cmap", &selectors(100)).is_ok());
    assert_eq!(cut(*b"cmap", &selectors(8000)).err(), Some(FontError::Broken(*b"cmap")));
}

/// Outlines of PostScript with `count` fonts inside, which are all the same empty dictionary.
fn fonts(count: usize) -> Vec<u8> {
    let mut out = vec![2, 0, 5, 0, 9];
    // The programs are at 18 and the fonts at 22.
    out.extend_from_slice(&[28, 0, 18, 17, 28, 0, 22, 12, 36]);
    put32(&mut out, 0);
    put32(&mut out, 0);
    put32(&mut out, count);
    out.push(1);
    out.resize(out.len() + count + 1, 1);
    out
}

#[test]
fn a_table_has_the_fonts_that_a_byte_can_name() {
    assert!(cut(*b"CFF2", &fonts(256)).is_ok());
    assert_eq!(cut(*b"CFF2", &fonts(257)).err(), Some(FontError::Broken(*b"CFF2")));
}

/// A name of `length` characters.
fn name(length: usize) -> Vec<u8> {
    let mut out = Vec::new();
    put16(&mut out, &[0, 1, 18, 3, 1, 0x0409, 1, 2 * length, 0]);
    put16(&mut out, &vec![97; length]);
    out
}

#[test]
fn a_name_that_is_no_name_is_not_read() {
    let family = |length| Font::read(&with(1, &name(length), |_| *b"name")).expect("its tables are there").family();
    assert_eq!(family(200), Some("a".repeat(200)));
    assert_eq!(family(20_000), None);
}
