//! The references of HTML, by the rules of the tokenizer of the HTML standard.

use rt_std_text::html::unescape;

const NAMES: &str = include_str!("../data/html-references.txt");

fn shown(text: &str) -> String {
    String::from_utf8(unescape(text.as_bytes())).expect("UTF-8")
}

#[test]
fn every_name_of_the_standard_gives_its_characters() {
    let mut names = 0;
    for line in NAMES.lines() {
        let (name, points) = line.split_once(' ').expect("a name and its code points");
        let points = points.split(' ').map(|point| u32::from_str_radix(point, 16).expect("a code point"));
        let characters: String = points.map(|point| char::from_u32(point).expect("a character")).collect();
        assert_eq!(shown(&format!("<&{name}>")), format!("<{characters}>"), "{name}");
        names += 1;
    }
    assert_eq!(names, 2231);
}

#[test]
fn a_name_without_its_end_is_the_longest_of_those_that_need_none() {
    assert_eq!(shown("&amp &ampx &notit; &notin; &not"), "& &x ¬it; ∉ ¬");
    assert_eq!(shown("&alpha &unknown; & && &; &a"), "&alpha &unknown; & && &; &a");
    assert_eq!(shown("&amp;lt;"), "&lt;");
}

#[test]
fn a_number_gives_its_character() {
    assert_eq!(shown("&#233;&#xE9;&#XE9;&#233 &#x1F600;"), "ééé\u{E9} 😀");
    assert_eq!(shown("&#0;&#xD800;&#x110000;&#99999999999999999999;"), "\u{FFFD}".repeat(4));
    assert_eq!(shown("&#x80;&#x81;&#146;&#x9F;&#xA0;"), "€\u{81}’Ÿ\u{A0}");
    assert_eq!(shown("&#; &#x; &#xg; &#a; &#"), "&#; &#x; &#xg; &#a; &#");
}

#[test]
fn the_rest_of_the_text_stays_as_it_is() {
    assert_eq!(shown(""), "");
    assert_eq!(shown("año 😀"), "año 😀");
    // U+D800 alone.
    assert_eq!(unescape(&[0xED, 0xA0, 0x80, b'&', b'l', b't', b';']), [0xED, 0xA0, 0x80, b'<']);
}
