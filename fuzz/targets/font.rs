//! crates: rt-font
//! The fonts of a project (045 FR-006): any file gives a font or a problem, and a cut font is read again.

use rt_font::Font;

pub fn fuzz(data: &[u8]) {
    let Ok(font) = Font::read(data) else { return };
    let characters = "afiáz☀😀".chars().collect();
    let Ok(cut) = font.subset(&characters) else { return };
    let again = Font::read(&cut.sfnt()).expect("a cut font is a font");
    for character in &characters {
        assert_eq!(again.has(*character), font.has(*character), "{character}");
    }
    assert!(Font::read(&cut.woff2()).is_ok());
}
