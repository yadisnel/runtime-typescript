//! The algorithms over the Unicode tables: what each language changes, lone surrogates, the width of a text, and time
//! in proportion to the length. The conformance files of Unicode are in the tests of `rt-cldrgen`.

use rt_cldr::case::{self, Language};
use rt_cldr::{Form, Granularity, breaks, combining_class, is_normalized, is_word, normalize, width};

fn cps(text: &str) -> Vec<u32> {
    text.chars().map(u32::from).collect()
}

fn string(cps: &[u32]) -> String {
    cps.iter().map(|cp| char::from_u32(*cp).expect("a scalar value")).collect()
}

fn lower(tag: &str, text: &str) -> String {
    string(&case::lower(Language::of(tag), &cps(text)))
}

fn upper(tag: &str, text: &str) -> String {
    string(&case::upper(Language::of(tag), &cps(text)))
}

fn title(tag: &str, text: &str) -> String {
    string(&case::title(Language::of(tag), &cps(text)))
}

fn split(granularity: Granularity, text: &str) -> Vec<&str> {
    let mut start = 0;
    let places = text.char_indices().map(|(at, c)| (at, u32::from(c)));
    breaks(granularity, places, text.len()).map(|end| &text[std::mem::replace(&mut start, end)..end]).collect()
}

#[test]
fn turkish_has_two_letters_i() {
    assert_eq!(upper("tr", "ısı iki"), "ISI İKİ");
    assert_eq!(lower("az-Latn-AZ", "ISI İKİ"), "ısı iki");
    assert_eq!(lower("tr", "I\u{307} I\u{323}\u{307} Ia\u{307}"), "i i\u{323} ıa\u{307}");
    assert_eq!(title("tr", "istanbul"), "İstanbul");
    assert_eq!(upper("en", "ı i"), "I I");
    assert_eq!(lower("en", "İ"), "i\u{307}");
}

#[test]
fn lithuanian_keeps_the_dot_under_an_accent() {
    assert_eq!(lower("lt", "Ì Í Ĩ"), "i\u{307}\u{300} i\u{307}\u{301} i\u{307}\u{303}");
    assert_eq!(
        lower("lt", "I\u{300} J\u{323}\u{301} Į\u{303} I J\u{323}"),
        "i\u{307}\u{300} j\u{307}\u{323}\u{301} į\u{307}\u{303} i j\u{323}"
    );
    assert_eq!(upper("lt", "i\u{307}\u{300} a\u{307}"), "I\u{300} A\u{307}");
}

#[test]
fn greek_loses_its_accents_in_upper_case() {
    assert_eq!(upper("el", "Μαΐου άυλος ρωμέικα"), "ΜΑΪΟΥ ΑΫΛΟΣ ΡΩΜΕΪΚΑ");
    assert_eq!(upper("el", "ή Ή, μή η\u{301}"), "Ή Ή, ΜΗ Η\u{301}");
    assert_eq!(upper("el", "ᾠδή α\u{345} ἔργον"), "ΩΙΔΗ ΑΙ ΕΡΓΟΝ");
    assert_eq!(upper("el", "α\u{301}ι α\u{344} ου"), "ΑΙ\u{308} Α\u{308} ΟΥ");
    assert_eq!(upper("el", "ñ ϣ"), "Ñ Ϣ");
    assert_eq!(upper("en", "ή"), "Ή");
}

#[test]
fn a_sigma_at_the_end_of_a_word_is_another_letter() {
    assert_eq!(lower("en", "ΟΔΟΣ ΣΑΣ."), "οδος σας.");
    assert_eq!(lower("en", "Σ ΑΣ\u{301}Α"), "σ ασ\u{301}α");
}

#[test]
fn a_title_has_its_first_letter_in_title_case() {
    assert_eq!(title("en", "ǆUNGLA"), "ǅungla");
    assert_eq!(title("en", "«ßA»"), "«Ssa»");
    assert_eq!(title("en", "ΟΔΟΣ"), "Οδος");
    assert_eq!(title("nl", "ijsland"), "IJsland");
    assert_eq!(title("en", "ijsland"), "Ijsland");
    assert_eq!(title("hy", "և"), "Եվ");
    assert_eq!(title("en", "123"), "123");
}

#[test]
fn folding_compares_without_case() {
    let fold = |text: &str| string(&case::fold(cps(text).into_iter()).collect::<Vec<_>>());
    assert_eq!(fold("STRASSE ΣΑΣ"), fold("straße σας"));
    assert_eq!(case::fold([0xD800].into_iter()).collect::<Vec<_>>(), [0xD800]);
}

#[test]
fn lone_surrogates_stay() {
    let text = [0x61, 0xD800, 0x301, 0xDC00];
    for form in [Form::Nfc, Form::Nfd, Form::Nfkc, Form::Nfkd] {
        assert!(normalize(form, text.into_iter()).eq(text));
    }
    assert_eq!(case::upper(Language::Root, &text), [0x41, 0xD800, 0x301, 0xDC00]);
    assert_eq!(case::lower(Language::Root, &text), text);
    let ends: Vec<usize> = breaks(Granularity::Grapheme, text.into_iter().enumerate(), 4).collect();
    assert_eq!(ends, [1, 3, 4], "a mark joins the surrogate before it");
}

#[test]
fn marks_go_in_order_and_compose() {
    let form = |form: Form, text: &str| string(&normalize(form, cps(text).into_iter()).collect::<Vec<_>>());
    assert_eq!(form(Form::Nfc, "a\u{301}\u{323}"), "ạ\u{301}");
    assert_eq!(form(Form::Nfd, "각"), "\u{1100}\u{1161}\u{11A8}");
    assert_eq!(form(Form::Nfc, "\u{1100}\u{1161}\u{11A8}"), "각");
    assert_eq!(form(Form::Nfkc, "ﬁ ①"), "fi 1");
    assert!(is_normalized(Form::Nfc, "año".chars().map(u32::from)));
    assert!(!is_normalized(Form::Nfd, "año 각".chars().map(u32::from)));
    assert!(!is_normalized(Form::Nfd, "각".chars().map(u32::from)));
    assert!(!is_normalized(Form::Nfc, "a\u{301}".chars().map(u32::from)), "it composes");
    assert!(!is_normalized(Form::Nfd, "a\u{301}\u{323}".chars().map(u32::from)), "out of order");
    assert_eq!((combining_class(0x301), combining_class(0x61)), (230, 0));
}

#[test]
fn texts_split() {
    assert_eq!(split(Granularity::Grapheme, "né\u{301}🇪🇸🇫🇷क्षि\r\n"), ["n", "é\u{301}", "🇪🇸", "🇫🇷", "क्षि", "\r\n"]);
    assert_eq!(split(Granularity::Word, "can't pay 3,50 €"), ["can't", " ", "pay", " ", "3,50", " ", "€"]);
    assert_eq!(
        split(Granularity::Sentence, "Costó 3.50. ¿Sí? \"No.\" Sr. pérez."),
        ["Costó 3.50. ", "¿Sí? ", "\"No.\" ", "Sr. pérez."]
    );
    for granularity in [Granularity::Grapheme, Granularity::Word, Granularity::Sentence] {
        assert!(split(granularity, "").is_empty());
    }
}

#[test]
fn a_grapheme_has_a_width() {
    let of = |text: &str| width(text.chars().map(u32::from));
    let widths = ["a", "é", "e\u{301}", "漢", "ｱ", "Ａ", "👍🏽", "❤", "❤\u{FE0F}", "🇪🇸", "\u{301}", "\u{AD}", "", "한"];
    assert_eq!(widths.map(of), [1, 1, 1, 2, 1, 2, 2, 1, 2, 2, 0, 1, 0, 2]);
    assert_eq!(of("\u{1112}\u{1161}\u{11AB}"), 2, "the letters of a syllable are in one cell");
}

#[test]
fn long_runs_take_time_in_proportion_to_their_length() {
    const LENGTH: usize = 400_000;
    let runs: [Vec<u32>; 5] = [
        vec![0x301; LENGTH],
        [0x61, 0x2E, 0x301].repeat(LENGTH / 3),
        [0x3A3, 0x27].repeat(LENGTH / 2),
        vec![0x2E; LENGTH],
        [0x49, 0x323].repeat(LENGTH / 2),
    ];
    for run in runs {
        assert_eq!(normalize(Form::Nfc, run.iter().copied()).count().min(1), 1);
        for tag in ["en", "tr", "lt", "el"] {
            assert!(!case::lower(Language::of(tag), &run).is_empty());
            assert!(!case::upper(Language::of(tag), &run).is_empty());
        }
        for granularity in [Granularity::Grapheme, Granularity::Word, Granularity::Sentence] {
            let ends = breaks(granularity, run.iter().copied().enumerate(), run.len());
            assert_eq!(ends.last(), Some(run.len()));
        }
    }
}

#[test]
fn a_word_is_not_what_is_between_words() {
    for word in [
        "ñu",
        "3.5",
        "can't",
        "a_b",
        "_1",
        "__",
        "カタカナ",
        "漢",
        "ひ",
        "สวัสดี",
        "한국어",
        "א״ב",
        "Ⅳ",
        "ー_",
        "e\u{301}",
    ] {
        assert!(is_word(cps(word)), "{word}");
    }
    for other in ["", "_", " ", ",", "%", "😀", "½", "²", "\u{301}", "\u{200d}", "🇪🇸"] {
        assert!(!is_word(cps(other)), "{other}");
    }
    assert!(!is_word([0xd800]));
}
