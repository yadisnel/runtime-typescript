//! The members of `String` that use the tables of Unicode, with what Node gives, and the grammar of the locale tags.

use rt_std_lang::locale::is_well_formed;
use rt_std_lang::string::{Form, form, normalize, to_locale_case};

/// U+D800 and U+DFFF, each one alone.
const LONE: [&[u8]; 2] = [&[0xED, 0xA0, 0x80], &[0xED, 0xBF, 0xBF]];

fn normalized(text: &str, form: Form) -> String {
    normalize(text.as_bytes(), form).map_or_else(|| text.to_owned(), |out| String::from_utf8(out).expect("UTF-8"))
}

fn cased(text: &str, tag: &str, upper: bool) -> String {
    String::from_utf8(to_locale_case(text.as_bytes(), tag, upper)).expect("UTF-8")
}

#[test]
fn each_form_gives_its_text() {
    let text = "\u{1E9B}\u{323}";
    assert_eq!(normalized(text, Form::Nfc), "\u{1E9B}\u{323}");
    assert_eq!(normalized(text, Form::Nfd), "\u{17F}\u{323}\u{307}");
    assert_eq!(normalized(text, Form::Nfkc), "\u{1E69}");
    assert_eq!(normalized(text, Form::Nfkd), "s\u{323}\u{307}");
    assert_eq!(normalized("\u{2F81A}\u{AC01}", Form::Nfd), "\u{51AC}\u{1100}\u{1161}\u{11A8}");
}

#[test]
fn a_text_already_in_its_form_is_not_copied() {
    assert_eq!(normalize(b"plain", Form::Nfd), None);
    assert_eq!(normalize("\u{F1}".as_bytes(), Form::Nfc), None);
    assert!(normalize("\u{F1}".as_bytes(), Form::Nfd).is_some());
}

#[test]
fn only_the_four_names_are_forms() {
    let names = [&b"NFC"[..], b"NFD", b"NFKC", b"NFKD"].map(form);
    assert_eq!(names, [Form::Nfc, Form::Nfd, Form::Nfkc, Form::Nfkd].map(Some));
    assert_eq!([&b""[..], b"nfc", b"NFX"].map(form), [None; 3]);
}

#[test]
fn each_language_has_its_case() {
    assert_eq!(cased("title I", "tr", true), "T\u{130}TLE I");
    assert_eq!(cased("TITLE I", "az-Latn", false), "t\u{131}tle \u{131}");
    assert_eq!(cased("title", "en-US", true), "TITLE");
    assert_eq!(cased("title", "", true), "TITLE");
    assert_eq!(cased("\u{3AC}\u{3C2}", "el", true), "\u{391}\u{3A3}");
    assert_eq!(cased("I\u{300}", "lt", false), "i\u{307}\u{300}");
    assert_eq!(cased("\u{39F}\u{3A3}", "en", false), "\u{3BF}\u{3C2}");
    assert_eq!(cased("stra\u{DF}e", "de", true), "STRASSE");
    assert_eq!(cased("\u{10428}", "en", true), "\u{10400}");
}

#[test]
fn a_lone_surrogate_passes_as_it_is() {
    for lone in LONE {
        let text = [b"a", lone, "\u{F1}".as_bytes()].concat();
        assert_eq!(normalize(&text, Form::Nfd), Some([b"a", lone, "n\u{303}".as_bytes()].concat()));
        assert_eq!(to_locale_case(&text, "tr", true), [b"A", lone, "\u{D1}".as_bytes()].concat());
    }
}

#[test]
fn the_tags_of_the_grammar_are_well_formed() {
    let tags = concat!(
        "es yue ES-es sr-Latn-RS es-419 sl-rozaj-biske-1994 de-1996 en-u-nu-latn-ca-gregory en-u-attr en-u-kn ",
        "en-t-de-latn-m0-true en-t-m0-ungegn-2007 en-a-bb-x-a-1 en-x-priv abcde",
    );
    let wrong: Vec<&str> = tags.split(' ').filter(|tag| !is_well_formed(tag)).collect();
    assert_eq!(wrong, [""; 0]);
}

#[test]
fn any_other_tag_is_not() {
    // The first one is the empty tag.
    let tags = concat!(
        " e es_ES root- -es es--ES abcd x-priv i-klingon en-u en-u- en-t en-t-m0 en-t-de-1996-1996 en-a en-x ",
        "en-a-bb-a-cc de-1996-1996 sl-ROZAJ-rozaj es-ES-US en-\u{F1} en-u-nu-toolongtype es-abc",
    );
    let wrong: Vec<&str> = tags.split(' ').filter(|tag| is_well_formed(tag)).collect();
    assert_eq!(wrong, [""; 0]);
}
