//! The native functions of `rt:text`. The conformance files of the segments are in the tests of `rt-cldr`.

use rt_std_text::unicode::{Class, Granularity, class, fold, segments, title, width};

/// U+D800 alone.
const LONE: &[u8] = &[0xED, 0xA0, 0x80];

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).expect("UTF-8")
}

#[test]
fn a_text_is_the_segments_it_breaks_into() {
    let shown = |of: &'static str, granularity| -> Vec<&str> {
        segments(of.as_bytes(), granularity).into_iter().map(text).collect()
    };
    assert_eq!(shown("ae\u{301}👨‍👩‍👧🇪🇸", Granularity::Grapheme), ["a", "e\u{301}", "👨‍👩‍👧", "🇪🇸"]);
    assert_eq!(shown("It's 3.5, ok", Granularity::Word), ["It's", " ", "3.5", ",", " ", "ok"]);
    assert!(shown("", Granularity::Word).is_empty());
    assert_eq!(segments(&[b"a", LONE, b"b"].concat(), Granularity::Grapheme), [b"a", LONE, b"b"]);
}

#[test]
fn a_wide_letter_and_an_emoji_take_two_cells() {
    let widths = ["", "plain", "日本", "👨‍👩‍👧", "e\u{301}", "a\u{200B}b", "\t"].map(|text| width(text.as_bytes()));
    assert_eq!(widths, [0, 5, 4, 2, 1, 2, 0]);
}

#[test]
fn folding_makes_equal_what_differs_in_case() {
    assert_eq!(text(&fold("Straße ΣΑΣ İ".as_bytes())), "strasse σασ i\u{307}");
    assert_eq!(fold(LONE), LONE);
}

#[test]
fn the_title_of_a_word_follows_its_language() {
    let titled = |word: &str, tag: &str| text(&title(word.as_bytes(), tag)).to_owned();
    assert_eq!(titled("hELLO", ""), "Hello");
    assert_eq!(titled("istanbul", "tr"), "İstanbul");
    assert_eq!(titled("ijsland", "nl-NL"), "IJsland");
}

#[test]
fn a_code_point_has_one_class() {
    let classes = ['a', 'Ñ', '日', '7', '\u{301}', '_', '\u{1C5}', 'ª'].map(|c| class(u32::from(c)));
    let (letter, capital) = (Class::Letter, Class::Capital);
    let wanted = [letter, capital, letter, Class::Number, Class::Mark, Class::Other, capital, letter];
    assert_eq!(classes, wanted);
    assert_eq!(class(0xD800), Class::Other);
}
