//! The modules that the imports of assets give (045 `contracts/api-assets.md`).

use std::collections::BTreeMap;

use rtc_assets::font::Face;
use rtc_assets::image::{Kept, picture};
use rtc_assets::module::{ImageFacts, Kind, classes, file, font, kind};

/// No build came before.
struct Nothing;

impl Kept for Nothing {
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn write(&self, _: &str, _: &[u8]) {}
}

#[test]
fn the_end_of_a_path_says_what_a_file_is() {
    let kinds = [
        ("a.png", Kind::Image),
        ("a.JPG", Kind::Image),
        ("a.svg", Kind::Image),
        ("a.woff", Kind::Font),
        ("a.otf", Kind::Font),
        ("a.module.css", Kind::Classes),
        ("a.css", Kind::Sheet),
        ("module.css", Kind::Sheet),
        ("a.txt", Kind::File),
        ("a", Kind::File),
    ];
    for (path, wanted) in kinds {
        assert_eq!(kind(path), wanted, "{path}");
    }
}

#[test]
fn an_image_has_its_size_and_its_smaller_files() {
    let bytes = include_bytes!("../../rt-image/tests/vectors/source-45x35.png");
    let picture = picture("a.png", bytes, &[20], &Nothing).expect("an image");
    let facts = ImageFacts::of(&picture, |name| format!("/_a/{name}"));
    assert_eq!((facts.width, facts.height, facts.media_type.as_str()), (45, 35, "image/png"));
    let sources: Vec<(&str, u32)> = facts.sources.iter().map(|(kind, width, _)| (*kind, *width)).collect();
    assert_eq!(sources, [("image/avif", 20), ("image/webp", 20)]);
    let text = facts.module();
    let ends = "\n    { type: \"image/avif\", width: 20, url: \"/_a/a-20.";
    assert!(text.contains(ends) && text.contains("blur: \"data:image/webp;base64,"), "{text}");
}

#[test]
fn an_image_with_no_smaller_file_has_an_empty_list() {
    let facts = ImageFacts { url: "/_a/a.svg".to_owned(), width: 1, height: 2, ..ImageFacts::default() };
    let text = facts.module();
    assert!(text.contains("  blur: null,\n") && text.contains("  sources: [],\n"), "{text}");
}

#[test]
fn the_classes_are_the_properties_of_an_object() {
    let names = [("a", "a_1"), ("b-c", "b-c_1")].map(|(name, own)| (name.to_owned(), own.to_owned()));
    let text = classes(&BTreeMap::from(names));
    assert_eq!(text, "const styles = {\n  \"a\": \"a_1\",\n  \"b-c\": \"b-c_1\",\n};\n\nexport default styles;\n");
    assert_eq!(classes(&BTreeMap::new()), "const styles = {};\n\nexport default styles;\n");
}

#[test]
fn a_text_of_a_file_cannot_end_the_string_that_has_it() {
    let face =
        Face { family: Some("A \"b\" \\ \n\u{2028}é".to_owned()), weight: "100 900".to_owned(), style: "italic" };
    let text = font(&face, "a", "/_a/a.woff2");
    let family = "\"A \\\"b\\\" \\\\ \\u{a}\\u{2028}é\"";
    let expected =
        format!("  family: {family},\n  url: \"/_a/a.woff2\",\n  weight: \"100 900\",\n  style: \"italic\",\n");
    assert_eq!(text, format!("const font = {{\n{expected}}};\n\nexport default font;\n"));
    assert!(font(&Face { family: None, ..face }, "a", "").contains("family: \"a\""));
    assert!(file("/_a/a.txt", "text/plain").contains("{ url: \"/_a/a.txt\", type: \"text/plain\" }"));
}
