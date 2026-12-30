//! The fonts of a project (045 FR-006).

use std::ops::RangeInclusive;

use rt_font::{Font, FontError};
use rtc_assets::font::{Characters, face, font};

const BOXES: &[u8] = include_bytes!("../../rt-font/tests/fonts/boxes.ttf");

/// The characters of the test font that are left with `texts` and `keep`.
fn left(texts: &[&str], keep: Option<&[RangeInclusive<char>]>) -> String {
    let characters = Characters::of(texts.iter().copied(), keep);
    let file = font(BOXES, &characters).expect("the font is right");
    assert_eq!(file.face.family.as_deref(), Some("Boxes"));
    assert_eq!((file.face.weight.as_str(), file.face.style), ("400 900", "normal"));
    assert_eq!(face(BOXES), Ok(file.face));
    let font = Font::read(&file.bytes).expect("the file is a font");
    "afiáz☀😀".chars().filter(|character| font.has(*character)).collect()
}

#[test]
fn a_font_has_the_characters_of_the_texts() {
    let none = Some(&[][..]);
    assert_eq!(left(&["fa", "☀"], none), "af☀");
    assert_eq!(left(&["Á"], none), "á", "a style sheet may show it in lower case");
    assert_eq!(left(&[], none), "");
}

#[test]
fn a_font_has_the_characters_that_the_project_keeps() {
    assert_eq!(left(&["😀"], None), "afiz😀");
    let keep = ['a'..='f', '☀'..='☀'];
    assert_eq!(left(&["z"], Some(&keep)), "afz☀");
}

#[test]
fn a_file_that_is_no_font_says_so() {
    let characters = Characters::of([].into_iter(), None);
    assert_eq!(font(b"GIF89a", &characters), Err(FontError::NotAFont));
}
