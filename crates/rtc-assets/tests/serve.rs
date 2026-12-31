//! What a program answers to the requests for its assets, from the section that the compiler writes.

use rt_std_assets::embedded::Assets;
use rt_std_assets::serve::{Answer, Body, answer};
use rtc_assets::output::Output;
use rtc_assets::section::{Embed, section};

/// A style sheet with its two variants, and an image, which has none.
fn outputs() -> [Output; 2] {
    let sheet = "a { color: red }\n".repeat(50);
    [Output::new("a.css", sheet.into_bytes()), Output::new("b.png", vec![7; 40])]
}

/// The status of an answer, its fields and which form of a file is its body.
type Answered = (u16, Vec<(&'static str, String)>, String);

/// What is answered to a request with `line`, a method and a path where `CSS` and `PNG` are the names of the files.
fn asked(line: &str, headers: &[(&str, &str)], embed: Embed) -> Option<Answered> {
    let outputs = outputs();
    let section = section(&outputs, embed).expect("it fits");
    let assets = Assets::of(&section).expect("a section");
    let line = line.replace("CSS", &outputs[0].name).replace("PNG", &outputs[1].name);
    let headers: Vec<(String, String)> =
        headers.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
    let Answer { status, headers, body } = answer(&assets, line.split_once(' ').expect("a line"), &headers)?;
    let body = match body {
        Body::Empty => "nothing".to_owned(),
        Body::File(name, length) => format!("{length} of {name}"),
        Body::Held(bytes) => {
            let forms = [("plain", Some(&outputs[0].plain)), ("gzip", outputs[0].gzip.as_ref())];
            let forms = forms.into_iter().chain([("brotli", outputs[0].brotli.as_ref())]);
            let image = [("image", Some(&outputs[1].plain))];
            let same = |form: Option<&Vec<u8>>| form.is_some_and(|form| form == bytes);
            forms.chain(image).find(|(_, form)| same(*form)).expect("one of the forms").0.to_owned()
        }
    };
    Some((status, headers, body))
}

/// The value of the field `name` of an answer.
fn field(answer: &Answered, name: &str) -> Option<String> {
    answer.1.iter().find(|(field, _)| *field == name).map(|(_, value)| value.clone())
}

#[test]
fn a_client_gets_the_smallest_form_that_it_takes() {
    let cases = [
        (None, "plain", None),
        (Some(""), "plain", None),
        (Some("identity"), "plain", None),
        (Some("gzip"), "gzip", Some("gzip")),
        (Some("gzip, deflate, br"), "brotli", Some("br")),
        (Some("GZIP;q=0.5, br;q=0"), "gzip", Some("gzip")),
        (Some("*"), "brotli", Some("br")),
        (Some("br;q=0.000, *;q=0.1"), "gzip", Some("gzip")),
        (Some("*;q=0"), "plain", None),
    ];
    for (accepted, wanted, encoding) in cases {
        let headers: Vec<(&str, &str)> = accepted.iter().map(|value| ("Accept-Encoding", *value)).collect();
        let answer = asked("GET /_a/CSS", &headers, Embed::All).expect("an asset");
        assert_eq!((answer.0, &*answer.2), (200, wanted), "{accepted:?}");
        assert_eq!(field(&answer, "content-encoding").as_deref(), encoding, "{accepted:?}");
        assert_eq!(field(&answer, "vary").as_deref(), Some("accept-encoding"));
    }
    let image = asked("GET /_a/PNG", &[("accept-encoding", "br")], Embed::All).expect("an asset");
    assert_eq!((&*image.2, field(&image, "vary")), ("image", None));
    assert_eq!(field(&image, "content-type").as_deref(), Some("image/png"));
    assert_eq!(field(&image, "cache-control").as_deref(), Some("public, max-age=31536000, immutable"));
}

#[test]
fn a_client_with_the_file_gets_no_bytes() {
    let brotli = ("accept-encoding", "br");
    let first = asked("GET /_a/CSS", &[brotli], Embed::All).expect("an asset");
    let tag = field(&first, "etag").expect("a tag");
    let hash = outputs()[0].name.split('.').nth(1).expect("the hash").to_owned();
    assert_eq!(tag, format!("\"{hash}-br\""));
    for known in [tag.clone(), format!("W/{tag}"), format!("\"other\", {tag}"), "*".to_owned()] {
        let again = asked("GET /_a/CSS", &[brotli, ("If-None-Match", &known)], Embed::All).expect("an asset");
        assert_eq!((again.0, &*again.2), (304, "nothing"), "{known}");
        assert_eq!((field(&again, "etag"), field(&again, "content-type")), (Some(tag.clone()), None));
    }
    // The tag of the brotli form is not the one of the plain bytes.
    let plain = asked("GET /_a/CSS", &[("if-none-match", &tag)], Embed::All).expect("an asset");
    assert_eq!((plain.0, field(&plain, "etag")), (200, Some(format!("\"{hash}\""))));
}

#[test]
fn the_tag_of_a_file_without_an_extension_is_its_hash() {
    let output = Output::new("LICENSE", b"text".to_vec());
    let bytes = section(std::slice::from_ref(&output), Embed::All).expect("a section");
    let assets = Assets::of(&bytes).expect("the assets");
    let found = answer(&assets, ("GET", &format!("/_a/{}", output.name)), &[]).expect("an asset");
    let hash = output.name.strip_prefix("LICENSE.").expect("the hash");
    assert_eq!(found.headers[0], ("etag", format!("\"{hash}\"")));
}

#[test]
fn a_file_of_the_folder_has_its_name_and_its_length() {
    let [sheet, image] = outputs();
    let gzip = asked("GET /_a/CSS", &[("accept-encoding", "gzip")], Embed::None).expect("an asset");
    let length = sheet.gzip.expect("a variant").len();
    assert_eq!(gzip.2, format!("{length} of {}.gz", sheet.name));
    let plain = asked("GET /_a/PNG", &[], Embed::None).expect("an asset");
    assert_eq!(plain.2, format!("40 of {}", image.name));
}

#[test]
fn only_what_there_is_can_be_read() {
    assert_eq!(asked("GET /about", &[], Embed::All), None);
    assert_eq!(asked("GET /_a", &[], Embed::All), None);
    for path in ["/_a/", "/_a/none.css", "/_a/../CSS", "/_a/CSS/"] {
        let answer = asked(&format!("GET {path}"), &[], Embed::All).expect("a path of the assets");
        assert_eq!(answer, (404, Vec::new(), "nothing".to_owned()), "{path}");
    }
    let head = asked("HEAD /_a/PNG", &[], Embed::All).expect("an asset");
    assert_eq!((head.0, &*head.2), (200, "image"), "the protocol leaves the bytes out");
    let post = asked("POST /_a/PNG", &[], Embed::All).expect("an asset");
    assert_eq!((post.0, field(&post, "allow").as_deref()), (405, Some("GET, HEAD")));
}
