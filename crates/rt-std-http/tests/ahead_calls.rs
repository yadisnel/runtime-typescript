//! The files of a program of tests, asked with the operation of the standard library. A process says once where its files
//! are, so there is one test.

use std::path::PathBuf;
use std::sync::OnceLock;

use rt_abi::calls::{Answer, Asked, Buffer};
use rt_std_http::ahead_calls::{AHEAD, Own, set_files};
use rt_std_http::assets::ServedAssets;
use rt_std_http::request::now;
use rt_std_http::routing::Routing;
use rtc_assets::output::Output;
use rtc_assets::section::{Embed, beside, section};

const LARGE: usize = 4096;

/// A small file, which is in the executable, and a large one, which is beside it.
static OUTPUTS: OnceLock<[Output; 2]> = OnceLock::new();

fn outputs() -> &'static [Output; 2] {
    OUTPUTS.get_or_init(|| [Output::new("a.txt", b"small".to_vec()), Output::new("b.bin", vec![7; LARGE])])
}

fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("rt-ahead-calls-{}", std::process::id()))
}

fn own() -> Own {
    let section = section(outputs(), Embed::UpTo(LARGE / 2)).expect("it fits");
    let rules = "permanent\u{1f}/old/:id\u{1f}/new/:id\u{1e}rewrite\u{1f}/say/:word\u{1f}/echo?word=:word";
    let routing = Routing::of(|key| match key {
        "routing.base_path" => Some("/shop"),
        "routing.trailing_slash" => Some("never"),
        _ => Some(rules),
    });
    Own { assets: ServedAssets::new(section.leak(), folder()), routing }
}

/// The status, the headers and the body that the operation gives; for a request of the program, a status of 0 and its
/// target.
fn asked(method: &str, target: &str, header: (&str, &str)) -> (Option<i64>, Vec<String>, Vec<u8>) {
    let texts = [method, target, header.0, header.1].map(str::to_owned).to_vec();
    let answer = now(Asked { operation: AHEAD, numbers: vec![0], texts, ..Asked::default() });
    let Answer { numbers, texts, bytes } = answer.expect("an answer");
    let body = bytes.into_iter().flat_map(|bytes| match bytes {
        Buffer::Outside(bytes) => bytes,
        other @ Buffer::Array(_) => panic!("{other:?}"),
    });
    let body: Vec<u8> = body.collect();
    if let Some(length) = numbers.get(1) {
        assert_eq!(usize::try_from(*length), Ok(body.len()));
    }
    (numbers.first().copied(), texts, body)
}

#[test]
fn a_test_gets_the_files_as_a_client_of_the_server() {
    let none = ("accept", "*/*");
    let [small, large] = outputs();
    let path = |output: &Output| format!("/shop/_a/{}", output.name);
    assert_eq!(asked("GET", &path(small), none).0, None, "nobody has said where the files are");

    set_files(own);
    std::fs::create_dir_all(folder()).expect("the folder");
    for (name, bytes) in beside(outputs(), Embed::UpTo(LARGE / 2)) {
        std::fs::write(folder().join(name), bytes).expect("the file");
    }
    let (status, headers, body) = asked("GET", &path(small), none);
    assert_eq!((status, body.as_slice()), (Some(200), &b"small"[..]));
    let at = headers.iter().position(|text| text == "etag").expect("a tag");
    let known = asked("GET", &path(small), ("if-none-match", &headers[at + 1]));
    assert_eq!((known.0, known.2), (Some(304), Vec::new()));
    assert_eq!(asked("POST", &path(small), none).0, Some(405));
    assert_eq!(asked("GET", "/shop/_a/none.txt", none).0, Some(404));

    let (status, _, body) = asked("GET", &path(large), none);
    assert!(status == Some(200) && body == vec![7; LARGE], "{status:?}, {} bytes", body.len());
    let (status, _, body) = asked("GET", &path(large), ("range", "bytes=4090-"));
    assert_eq!((status, body), (Some(206), vec![7; 6]));

    assert_eq!(asked("GET", &format!("/_a/{}", small.name), none).0, Some(404), "the files are under the base path");
    for (target, own) in [("/shop", "/"), ("/shop/a?b=c", "/a?b=c"), ("/shop/say/hi?x=1", "/echo?word=hi&x=1")] {
        assert_eq!(asked("GET", target, none), (Some(0), vec![own.to_owned()], Vec::new()));
    }
    for (target, place) in [("/shop/old/1?x=1", "/shop/new/1?x=1"), ("/shop/a/", "/shop/a")] {
        let location = ["Location", place].map(str::to_owned).to_vec();
        assert_eq!(asked("GET", target, none), (Some(308), location, Vec::new()));
    }
    std::fs::remove_dir_all(folder()).expect("the folder");
}
