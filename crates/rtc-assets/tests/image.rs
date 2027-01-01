//! The images of a project: the files that a page offers of each one, its placeholder and the ones of other builds.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use rt_image::{avif, webp};
use rtc_assets::image::{Format, ImageError, Kept, Picture, Variant, picture, size};
use rtc_assets::output::Output;
use rtc_assets::svg::{SvgError, svg};

#[derive(Default)]
struct Store {
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    made: Mutex<usize>,
}

impl Kept for Store {
    fn read(&self, key: &str) -> Option<Vec<u8>> {
        self.files.lock().expect("a store").get(key).cloned()
    }

    fn write(&self, key: &str, bytes: &[u8]) {
        *self.made.lock().expect("a count") += 1;
        self.files.lock().expect("a store").insert(key.to_owned(), bytes.to_vec());
    }
}

fn vector(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../rt-image/tests/vectors").join(name);
    fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// An image, its smaller files and what a page says of it.
struct Made {
    width: u32,
    height: u32,
    blur: Option<String>,
    original: Output,
    variants: Vec<(Variant, Output)>,
}

fn whole(name: &str, bytes: &[u8], widths: &[u32], store: &Store) -> Made {
    let picture = picture(name, bytes, widths, store).expect("an image");
    assert_eq!(size(bytes), Ok((picture.width, picture.height)));
    let output = |one: &Variant| (one.clone(), picture.output(one, store).expect("a file"));
    let variants = picture.variants.iter().map(output).collect();
    let Picture { width, height, blur, original, .. } = picture;
    Made { width, height, blur, original, variants }
}

fn made(name: &str, widths: &[u32]) -> Made {
    whole(name, &vector(name), widths, &Store::default())
}

#[test]
fn an_image_has_a_file_of_each_width_in_each_format() {
    let logo = made("source-180x100.png", &[90, 40, 90]);
    assert_eq!((logo.width, logo.height), (180, 100));
    assert_eq!(logo.original.plain, vector("source-180x100.png"));
    let told: Vec<_> = logo.variants.iter().map(|(one, output)| (one.format, one.width, output.media_type)).collect();
    let expected = [
        (Format::Avif, 40, "image/avif"),
        (Format::Avif, 90, "image/avif"),
        (Format::Webp, 40, "image/webp"),
        (Format::Webp, 90, "image/webp"),
    ];
    assert_eq!(told, expected);
    let size = |(one, output): &(Variant, Output)| match one.format {
        Format::Avif => avif::size(&output.plain),
        Format::Webp => webp::size(&output.plain),
    };
    let sizes: Vec<_> = logo.variants.iter().map(size).collect();
    // 40 by 22.2, and 90 by 50.
    assert_eq!(sizes, [Ok((40, 22)), Ok((90, 50)), Ok((40, 22)), Ok((90, 50))]);
    assert!(logo.variants[0].1.name.starts_with("source-180x100-40."), "{}", logo.variants[0].0.name);
}

#[test]
fn an_image_is_never_made_larger() {
    let small = made("source-13x9.png", &[8, 200, 400]);
    let widths: Vec<u32> = small.variants.iter().map(|(one, _)| one.width).collect();
    assert_eq!(widths, [8, 13, 8, 13]);
}

#[test]
fn a_placeholder_is_a_small_webp_in_the_page() {
    let logo = made("source-30x70.png", &[]);
    assert!(logo.variants.is_empty());
    let blur = logo.blur.expect("a placeholder");
    let bytes = rt_encoding_core::from_base64(blur.strip_prefix("data:image/webp;base64,").expect("WebP"));
    assert_eq!(webp::size(&bytes.expect("base64")), Ok((7, 16)));
    assert!(blur.len() < 400, "{}", blur.len());
}

#[test]
fn a_photograph_that_the_camera_turned_has_the_size_that_a_browser_shows() {
    let plain = made("turned-1.jpg", &[]);
    let turned = made("turned-6.jpg", &[]);
    let shown = |name: &str| rt_image::png::size(&vector(name)).expect("a size");
    assert_eq!((plain.width, plain.height), shown("turned-1.png"));
    assert_eq!((turned.width, turned.height), shown("turned-6.png"));
}

#[test]
fn an_animation_and_an_avif_go_as_they_are() {
    let moving = made("moving.gif", &[10]);
    assert_eq!((moving.blur, moving.variants.len()), (None, 0));
    assert_eq!(moving.original.plain, vector("moving.gif"));
    assert!(made("plain.gif", &[2]).blur.is_some());
    let small = made("source-13x9.png", &[13]).variants.remove(0).1.plain;
    let same = whole("a.avif", &small, &[4], &Store::default());
    assert_eq!((same.width, same.height, same.blur, same.variants.len()), (13, 9, None, 0));
}

#[test]
fn a_second_build_makes_no_image_again() {
    let store = Store::default();
    let bytes = vector("source-45x35.png");
    let files = |widths: &[u32]| whole("a.png", &bytes, widths, &store).variants;
    let first = files(&[20, 40]);
    assert_eq!(*store.made.lock().expect("a count"), 5);
    assert_eq!(files(&[20, 40]), first);
    assert_eq!(*store.made.lock().expect("a count"), 5);
    // Another width is one more file of each format.
    files(&[20, 30]);
    assert_eq!(*store.made.lock().expect("a count"), 7);
}

#[test]
fn a_file_that_is_no_image_says_why() {
    let refused = |bytes: &[u8]| picture("a.png", bytes, &[1], &Store::default()).expect_err("no image");
    assert_eq!(size(b"plain text"), Err(ImageError::Unknown));
    assert_eq!(refused(b"plain text"), ImageError::Unknown);
    assert_eq!(refused(b"").to_string(), "it is not a PNG, JPEG, WebP, GIF, AVIF or SVG image");
    let whole = vector("source.png");
    assert_eq!(refused(&whole[..60]).to_string(), "the file ends before the image does");
    assert_eq!(refused(b"<p>").to_string(), "the elements of the SVG do not close in order");
}

#[test]
fn an_svg_goes_without_what_a_browser_does_not_read() {
    let source = "\u{feff}<?xml version=\"1.0\"?>\n<!DOCTYPE svg PUBLIC \"x\" \"y\">\n<!-- made by hand -->\n\
        <svg  xmlns=\"http://www.w3.org/2000/svg\"\n  viewBox=\"0 0 24 12\" >\n  <metadata> <a><b/></a> </metadata>\n  \
        <title>A  mark</title>\n  <path d=\"M0 0\n L1 1\" id='a>b' />\n  <text> a <tspan>b</tspan> </text >\n\
        <style><![CDATA[ a > b {} ]]></style>\n</svg>\n";
    let made = svg(source.as_bytes()).expect("an SVG");
    assert_eq!(
        made.text,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 12\"><title>A  mark</title>\
         <path d=\"M0 0\n L1 1\" id='a>b'/><text> a <tspan>b</tspan> </text><style><![CDATA[ a > b {} ]]></style></svg>"
    );
    assert_eq!((made.width, made.height), (24, 12));
    let again = svg(made.text.as_bytes()).expect("an SVG");
    assert_eq!(again.text, made.text);
    let page = whole("mark.svg", source.as_bytes(), &[100], &Store::default());
    assert_eq!((page.width, page.height, page.variants.len()), (24, 12, 0));
    assert_eq!(page.original.plain, made.text.into_bytes());
}

#[test]
fn the_entities_of_an_svg_may_end_with_spaces() {
    let source = "<!DOCTYPE svg [ <!ENTITY red \"#f00\"> ] ><svg width=\"9\" height=\"9\"><path fill=\"&red;\"/></svg>";
    assert_eq!(svg(source.as_bytes()).expect("an SVG").text, source);
    assert!(svg(b"<!DOCTYPE svg [ <!ENTITY red \"#f00\"><svg width=\"9\" height=\"9\"/>").is_err());
}

#[test]
fn the_spaces_of_the_html_in_an_svg_stay() {
    let source = "<svg width=\"9\" height=\"9\"> <foreignObject><p>Hello <b>you</b> there</p></foreignObject> </svg>";
    let whole = "<svg width=\"9\" height=\"9\"><foreignObject><p>Hello <b>you</b> there</p></foreignObject></svg>";
    assert_eq!(svg(source.as_bytes()).expect("an SVG").text, whole);
}

#[test]
fn the_entities_of_an_svg_stay() {
    let source = "<!DOCTYPE svg [ <!ENTITY red \"#f00\"> ]><s:svg xmlns:s=\"u\" width=\"2\" height=\"3\"/>";
    let made = svg(source.as_bytes()).expect("an SVG");
    assert_eq!((made.text.as_str(), made.width, made.height), (source, 2, 3));
}

#[test]
fn the_size_of_an_svg_comes_from_its_attributes_or_its_shape() {
    let size = |attributes: &str| {
        let made = svg(format!("<svg {attributes}/>").as_bytes()).expect("an SVG");
        (made.width, made.height)
    };
    assert_eq!(size("width=\"10\" height='20px'"), (10, 20));
    assert_eq!(size("width=\"1in\" height=\"72pt\""), (96, 96));
    assert_eq!(size("width=\"25.4mm\" height=\"2.54cm\""), (96, 96));
    assert_eq!(size("width=\"50\" viewBox=\"0,0,10,20\""), (50, 100));
    assert_eq!(size("height=\"50\" viewBox=\"0 0 10 20\""), (25, 50));
    assert_eq!(size("width=\"100%\" height=\"2em\" viewBox=\"0 0 10 20\""), (10, 20));
    assert_eq!(size("width=\"0.2\" viewBox=\"0 0 0 20\""), (1, 150));
    assert_eq!(size("viewBox=\"0 0 inf 20\""), (300, 150));
    assert_eq!(size("height=\"-4\" viewBox=\"none\""), (300, 150));
}

#[test]
fn a_broken_svg_says_why() {
    for (source, error) in [
        ("<svg><g></svg>", SvgError::Unbalanced),
        ("<svg></svg></g>", SvgError::Unbalanced),
        ("<html/>", SvgError::Unbalanced),
        ("text", SvgError::Outside),
        ("<svg/> a", SvgError::Outside),
        ("<![CDATA[a]]><svg/>", SvgError::Outside),
        ("<svg/><svg/>", SvgError::Unbalanced),
        ("<svg><a b></a></svg>", SvgError::Attribute),
        ("<svg><a b=1></a></svg>", SvgError::Attribute),
        ("<svg><a b=\"1\"c=\"2\"></a></svg>", SvgError::Attribute),
        ("<svg><a =\"1\"/></svg>", SvgError::Attribute),
        ("<svg><a b=\"<\"/></svg>", SvgError::Attribute),
        ("<svg>< a/></svg>", SvgError::Attribute),
        ("<svg><g>", SvgError::Truncated),
        ("<svg a=\">", SvgError::Truncated),
        ("<svg></svg", SvgError::Truncated),
        ("<!-- <svg/>", SvgError::Truncated),
    ] {
        assert_eq!(svg(source.as_bytes()), Err(error), "{source}");
    }
    assert_eq!(svg(b"\xff").expect_err("no text").to_string(), "the SVG is not in UTF-8");
    assert_eq!(SvgError::Truncated.to_string(), "the SVG ends before its last element does");
}
