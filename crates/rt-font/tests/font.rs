//! Fonts whose glyphs are boxes, made with `fonts/make.py`: what is read from each file, and what is left of them when
//! they are cut (045 FR-006).

use std::collections::{BTreeMap, BTreeSet};

use rt_font::{Font, FontError};

const TRUE_TYPE: &[u8] = include_bytes!("fonts/boxes.ttf");
const POST_SCRIPT: &[u8] = include_bytes!("fonts/boxes.otf");
const WOFF: &[u8] = include_bytes!("fonts/boxes.woff");
const WOFF2: &[u8] = include_bytes!("fonts/boxes.woff2");
/// The glyphs of the fonts, in their order.
const GLYPHS: [&str; 17] = [
    ".notdef", "space", "a", "f", "i", "f_i", "a.sc", "acute", "aacute", "z", "face", "eye", "mouth", "a.alt", "sun",
    "ray", "z.sc",
];

fn read(bytes: &[u8]) -> Font {
    Font::read(bytes).expect("the font is right")
}

fn cut(bytes: &[u8], text: &str) -> Font {
    read(bytes).subset(&text.chars().collect()).expect("the font is right")
}

fn u16_at(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([bytes[at], bytes[at + 1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> usize {
    u16_at(bytes, at) << 16 | u16_at(bytes, at + 2)
}

/// The tables in the file of a font, read here on their own.
fn tables(file: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let records = (0..u16_at(file, 4)).map(|place| 12 + 16 * place);
    let table = |at: usize| file[u32_at(file, at + 8)..u32_at(file, at + 8) + u32_at(file, at + 12)].to_vec();
    records.map(|at| (String::from_utf8_lossy(&file[at..at + 4]).into_owned(), table(at))).collect()
}

/// The glyphs with an outline in a TrueType font.
fn drawn(font: &Font) -> Vec<&'static str> {
    let tables = tables(&font.sfnt());
    let (loca, is_long) = (&tables["loca"], u16_at(&tables["head"], 50) != 0);
    let place = |glyph: usize| if is_long { u32_at(loca, 4 * glyph) } else { 2 * u16_at(loca, 2 * glyph) };
    assert_eq!(place(GLYPHS.len()), tables["glyf"].len());
    (0..GLYPHS.len()).filter(|glyph| place(*glyph) < place(glyph + 1)).map(|glyph| GLYPHS[glyph]).collect()
}

#[test]
fn the_four_files_have_the_same_font() {
    let plain = tables(&read(TRUE_TYPE).sfnt());
    assert_eq!(tables(&read(WOFF).sfnt()), plain);
    let mut packed = tables(&read(WOFF2).sfnt());
    // The recommendation asks for the flag of a font that was changed without losing anything, and the sum follows it.
    let mut expected = plain;
    for tables in [&mut packed, &mut expected] {
        let head = tables.get_mut("head").expect("every font has it");
        head[8..12].fill(0);
        head[16] |= 8;
        // Its outlines are written again, with their glyphs at multiples of 4.
        tables.retain(|tag, _| !matches!(tag.as_str(), "glyf" | "loca"));
    }
    for (tag, table) in expected {
        assert_eq!(packed.get(&tag), Some(&table), "{tag}");
    }
    assert_eq!(drawn(&read(WOFF2)), drawn(&read(TRUE_TYPE)));
}

#[test]
fn the_outlines_of_a_woff2_are_those_that_it_was_made_from() {
    let outlines = |font: &Font| {
        let tables = tables(&font.sfnt());
        let place = |glyph: usize| 2 * u16_at(&tables["loca"], 2 * glyph);
        let own = |glyph: usize| tables["glyf"][place(glyph)..place(glyph + 1)].to_vec();
        (0..GLYPHS.len()).map(own).collect::<Vec<_>>()
    };
    for (glyph, (own, other)) in outlines(&read(WOFF2)).iter().zip(outlines(&read(TRUE_TYPE))).enumerate() {
        let length = own.len().min(other.len());
        assert_eq!(own[..length], other[..length], "{}", GLYPHS[glyph]);
        assert!(own[length..].iter().chain(&other[length..]).all(|byte| *byte == 0), "{}", GLYPHS[glyph]);
    }
}

#[test]
fn a_file_is_the_same_after_it_is_written_and_read() {
    for bytes in [TRUE_TYPE, POST_SCRIPT] {
        let file = read(bytes).sfnt();
        // The order of the tables changes the places in the header, and with them the number that makes the sum.
        let known = |file: &[u8]| {
            let mut tables = tables(file);
            tables.get_mut("head").expect("every font has it")[8..12].fill(0);
            tables
        };
        assert_eq!(known(&file), known(bytes));
        let sum = file.chunks(4).fold(0_usize, |sum, word| sum + u32_at(word, 0));
        assert_eq!(sum % (1 << 32), 0xB1B0_AFBA, "the sum that every font has");
        let packed = read(bytes).woff2();
        assert_eq!(packed.len() % 4, 0);
        assert_eq!(u32_at(&packed, 8), packed.len());
        let (own, mut again) = (tables(bytes), tables(&read(&packed).sfnt()));
        let head = again.get_mut("head").expect("every font has it");
        head[8..12].copy_from_slice(&own["head"][8..12]);
        head[16] &= !8;
        for (tag, table) in own {
            assert_eq!(again.get(&tag), Some(&table), "{tag}");
        }
    }
}

#[test]
fn a_cut_font_has_what_its_characters_may_show() {
    for (text, expected) in [
        ("", &[".notdef"][..]),
        // The small capital, and the one that a selector gives.
        ("a", &[".notdef", "a", "a.sc", "a.alt"]),
        ("f", &[".notdef", "f"]),
        ("fi", &[".notdef", "f", "i", "f_i"]),
        ("á", &[".notdef", "a", "a.sc", "acute", "aacute"]),
        ("😀", &[".notdef", "face", "eye", "mouth"]),
        ("☀", &[".notdef", "mouth", "sun", "ray"]),
        // Characters that the font does not have.
        ("Ω\u{FFFF}", &[".notdef"]),
    ] {
        for bytes in [TRUE_TYPE, WOFF2] {
            assert_eq!(drawn(&cut(bytes, text)), expected, "{text}");
        }
    }
}

#[test]
fn a_cut_font_maps_only_its_characters() {
    let font = cut(TRUE_TYPE, "aá😀Ω");
    for character in ['a', 'á', '😀'] {
        assert!(font.has(character), "{character}");
    }
    for character in ['f', 'z', '☀', 'Ω'] {
        assert!(!font.has(character), "{character}");
    }
    let tables = tables(&font.sfnt());
    assert_eq!((u16_at(&tables["OS/2"], 64), u16_at(&tables["OS/2"], 66)), (0x61, 0xFFFF));
    assert_eq!(tables["post"].len(), 32, "the names of the glyphs are of no use in a page");
}

#[test]
fn a_cut_font_keeps_its_colours_and_its_axis() {
    let (font, whole) = (tables(&cut(TRUE_TYPE, "a").sfnt()), tables(TRUE_TYPE));
    for tag in ["COLR", "CPAL", "fvar", "name"] {
        assert_eq!(font[tag], whole[tag], "{tag}");
    }
    assert!(font["gvar"].len() < whole["gvar"].len());
    let widths = |table: &[u8]| (0..GLYPHS.len()).map(|glyph| u16_at(table, 4 * glyph)).collect::<Vec<_>>();
    // `.notdef`, `a`, `a.sc` and `a.alt`; the last one is for any glyph after it.
    assert_eq!(widths(&font["hmtx"]), [400, 0, 402, 0, 0, 0, 406, 0, 0, 0, 0, 0, 0, 413, 0, 0, 416]);
}

#[test]
fn a_cut_font_of_post_script_keeps_the_subroutines_that_it_calls() {
    let outlines = |font: &Font| tables(&font.sfnt())["CFF "].clone();
    let whole = outlines(&read(POST_SCRIPT));
    let has = |table: &[u8], program: &[u8]| table.windows(program.len()).any(|bytes| bytes == program);
    // `size hlineto -107 callgsubr return` for `a` and for `z`, and `size vlineto return` for what they call.
    let (for_a, for_z) = ([216, 6, 32, 29, 11], [227, 6, 32, 29, 11]);
    let (shared, alone) = ([238, 7, 11], [205, 7, 11]);
    for program in [&for_a[..], &for_z, &shared, &alone] {
        assert!(has(&whole, program), "{program:?}");
    }
    let font = outlines(&cut(POST_SCRIPT, "a"));
    assert_eq!(font.len(), whole.len(), "every part stays in its place");
    assert!(has(&font, &for_a) && has(&font, &shared));
    assert!(!has(&font, &for_z) && !has(&font, &alone));
    // `i` has a mask after its hints, whose byte is no operator.
    let font = outlines(&cut(POST_SCRIPT, "i"));
    assert!(has(&font, &shared) && !has(&font, &for_a) && !has(&font, &alone));
    let packed = |font: &Font| font.woff2().len();
    assert!(packed(&cut(POST_SCRIPT, "a")) < packed(&read(POST_SCRIPT)));
}

#[test]
fn a_font_says_its_family() {
    for bytes in [TRUE_TYPE, POST_SCRIPT, WOFF, WOFF2] {
        assert_eq!(read(bytes).family().as_deref(), Some("Boxes"));
    }
    assert_eq!(cut(TRUE_TYPE, "a").family().as_deref(), Some("Boxes"));
}

#[test]
fn a_file_that_is_no_font_is_refused() {
    assert_eq!(Font::read(b""), Err(FontError::NotAFont));
    assert_eq!(Font::read(b"<svg></svg>"), Err(FontError::NotAFont));
    assert_eq!(Font::read(b"ttcf\0\x01\0\0"), Err(FontError::Collection));
    assert_eq!(Font::read(&TRUE_TYPE[..40]), Err(FontError::Broken(*b"sfnt")));
    assert_eq!(Font::read(&WOFF[..60]), Err(FontError::Broken(*b"wOFF")));
    assert_eq!(Font::read(&WOFF2[..60]), Err(FontError::Broken(*b"wOF2")));
    assert_eq!(FontError::Broken(*b"cmap").to_string(), "the part `cmap` of the font is missing or broken");
}

/// No byte of a font makes the program stop: the answer is a font or an error.
#[test]
fn a_changed_byte_is_an_error_or_another_font() {
    let text: BTreeSet<char> = "afiáz😀☀".chars().collect();
    for bytes in [TRUE_TYPE, POST_SCRIPT, WOFF, WOFF2] {
        for at in 0..bytes.len() {
            for change in [0x01, 0x80, 0xFF] {
                let mut other = bytes.to_vec();
                other[at] ^= change;
                if let Ok(font) = Font::read(&other).and_then(|font| font.subset(&text)) {
                    drop(font.sfnt());
                }
            }
        }
    }
}

const POSITIONS: &[u8] = include_bytes!("fonts/positions.ttf");
/// Each rule of `GPOS` in that font has a number of its own among these.
const RULES: std::ops::RangeInclusive<usize> = 10_001..=10_061;
/// The glyphs that `GSUB` gives there, whose numbers no count of the table reaches.
const GIVEN: [usize; 7] = [5, 6, 11, 12, 13, 15, 16];

/// The numbers of two bytes of a table, each with its place.
fn numbers(table: &[u8]) -> impl Iterator<Item = (usize, usize)> {
    (0..table.len() - 1).step_by(2).map(|at| (at, u16_at(table, at)))
}

/// The table `tag` of the whole font and the one of the font cut to `text`, which has every part in its place.
fn both(tag: &str, text: &str) -> [Vec<u8>; 2] {
    let made = [tables(POSITIONS)[tag].clone(), tables(&cut(POSITIONS, text).sfnt())[tag].clone()];
    assert_eq!(made[0].len(), made[1].len(), "{tag}");
    made
}

#[test]
fn a_cut_font_keeps_the_positions_of_its_glyphs() {
    for (text, kept) in [
        ("", &[][..]),
        // A letter alone, with the place where a mark joins it.
        ("a", &[10_001, 10_042]),
        // Both ends of a stroke that joins the next letter.
        ("f", &[10_031, 10_032]),
        ("z", &[10_002, 10_033, 10_043]),
        // The pair of the two, by glyphs and by classes. The pair of `f` with `z` goes, since no `f` is left.
        ("az", &[10_001, 10_002, 10_014, 10_023, 10_033, 10_042, 10_043]),
        ("zi", &[10_002, 10_013, 10_022, 10_033, 10_043]),
        // The ligature, with a place for a mark in each half.
        ("fi", &[10_011, 10_031, 10_032, 10_051, 10_052]),
        ("fia", &[10_001, 10_011, 10_012, 10_021, 10_031, 10_032, 10_042, 10_051, 10_052]),
    ] {
        let [whole, left] = both("GPOS", text);
        let left: BTreeSet<usize> = numbers(&left).map(|(_, number)| number).collect();
        let rules = numbers(&whole).map(|(_, number)| number).filter(|number| RULES.contains(number));
        let found: BTreeSet<usize> = rules.filter(|number| left.contains(number)).collect();
        assert_eq!(found.into_iter().collect::<Vec<_>>(), kept, "{text}");
    }
}

#[test]
fn a_cut_font_keeps_the_substitutions_of_its_glyphs() {
    for (text, erased) in [
        ("", &GIVEN[..]),
        ("a", &[5, 11, 12, 15, 16]),
        ("z", &[5, 6, 11, 12, 13, 15]),
        ("fi", &[6, 11, 12, 13, 15, 16]),
        ("afiz😀☀", &[]),
    ] {
        let [whole, left] = both("GSUB", text);
        let changed = numbers(&whole).zip(numbers(&left)).filter(|(whole, left)| whole != left);
        let found: BTreeSet<usize> = changed.map(|((_, number), _)| number).filter(|n| GIVEN.contains(n)).collect();
        assert_eq!(found.into_iter().collect::<Vec<_>>(), erased, "{text}");
    }
}

#[test]
fn a_cut_font_keeps_how_its_numbers_vary() {
    // The pair of `z` with `i` varies by 500, and the one of `a` with `z` by 700.
    for (text, erased) in [("a", &[500, 700][..]), ("zi", &[700]), ("az", &[500]), ("azi", &[])] {
        let [whole, left] = both("GDEF", text);
        let changed = numbers(&whole).zip(numbers(&left)).filter(|(whole, left)| whole != left);
        assert_eq!(changed.map(|((_, number), _)| number).collect::<Vec<_>>(), erased, "{text}");
    }
    // The width of each glyph varies by a number of its own.
    let [whole, left] = both("HVAR", "az");
    let changed = numbers(&whole).zip(numbers(&left)).filter(|(whole, left)| whole != left);
    let found: Vec<&str> = changed.map(|((_, number), _)| GLYPHS[(number - 700) / 7]).collect();
    let kept: Vec<&str> = GLYPHS.into_iter().filter(|name| !found.contains(name)).collect();
    assert_eq!(kept, [".notdef", "a", "a.sc", "z", "a.alt", "z.sc"]);
}
