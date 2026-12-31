//! The files of a program of tests, asked with the operation of the standard library. A process says once where its files
//! are, so there is one test.

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::OnceLock;
use std::task::{Context, Poll, Waker};

use rt_abi::calls::{Answer, Asked, Buffer};
use rt_std_http::ahead_calls::{AHEAD, ELSEWHERE, LEAVE, MORE, Own, set_files};
use rt_std_http::assets::ServedAssets;
use rt_std_http::request::{now, wait};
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
    let rules = format!("{rules}\u{1e}rewrite\u{1f}/else/:id\u{1f}http://127.0.0.1:{}/:id", other());
    let routing = Routing::of(|key| match key {
        "routing.base_path" => Some("/shop"),
        "routing.trailing_slash" => Some("never"),
        "routing.rules" => Some(&*rules),
        _ => None,
    });
    Own { assets: ServedAssets::new(section.leak(), folder()), routing, request_ms: 300 }
}

/// The port of another server, which answers each connection with what it got.
fn other() -> u16 {
    static PORT: OnceLock<u16> = OnceLock::new();
    *PORT.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = listener.local_addr().expect("its address").port();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().map_while(Result::ok) {
                let mut got = vec![0; 4096];
                let length = stream.read(&mut got).unwrap_or(0);
                let got = String::from_utf8_lossy(&got[..length]).into_owned();
                let head = "HTTP/1.1 201 Made\r\nConnection: close, X-Hop\r\nX-Hop: 1\r\nX-Own: 1";
                let _ = write!(stream, "{head}\r\nContent-Length: {}\r\n\r\n{got}", got.len());
            }
        });
        port
    })
}

/// Runs an operation that waits. Without a core, it waits for the system.
fn waited(operation: i64, numbers: Vec<i64>, texts: &[&str], bytes: &[u8]) -> Result<Answer, Answer> {
    let texts = texts.iter().map(|text| (*text).to_owned()).collect();
    let mut work = pin!(wait(Asked { operation, numbers, texts, bytes: vec![bytes.to_vec()], ..Asked::default() }));
    loop {
        if let Poll::Ready(ended) = work.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return ended;
        }
        std::thread::yield_now();
    }
}

fn a_request_goes_to_another_server() {
    let none = ("accept", "*/*");
    assert_eq!(asked("GET", "/shop/else/a", none).0, Some(1));
    let texts = ["POST", "/shop/else/a?x=1", "host", "a.test", "te", "trailers"];
    let answer = waited(ELSEWHERE, vec![0], &texts, b"hi").expect("an answer");
    let place = answer.numbers[0];
    assert!(place > 0 && answer.numbers[1..] == [201, 0], "{:?}", answer.numbers);
    let headers = answer.texts.concat().to_ascii_lowercase();
    assert!(headers.contains("x-own1") && !headers.contains("x-hop") && !headers.contains("close"), "{headers}");
    let mut body = Vec::new();
    loop {
        let part = waited(MORE, vec![0, place], &[], b"").expect("a part");
        if part.numbers == [0] {
            break;
        }
        body.extend(part.bytes.into_iter().flat_map(|bytes| match bytes {
            Buffer::Outside(bytes) => bytes,
            other @ Buffer::Array(_) => panic!("{other:?}"),
        }));
    }
    let got = String::from_utf8(body).expect("a text").to_ascii_lowercase();
    assert!(got.starts_with("post /a?x=1 http/1.1\r\n") && got.ends_with("\r\n\r\nhi"), "{got}");
    assert!(got.contains("x-forwarded-host: a.test") && got.contains("x-forwarded-for: 127.0.0.1"), "{got}");
    assert!(!got.contains("trailers"), "{got}");
    assert!(waited(MORE, vec![0, place], &[], b"").is_err(), "the body has ended");

    let place = waited(ELSEWHERE, vec![0], &["GET", "/shop/else/a"], b"").expect("an answer").numbers[0];
    now(Asked { operation: LEAVE, numbers: vec![0, place], ..Asked::default() }).expect("it goes");
    assert!(waited(MORE, vec![0, place], &[], b"").is_err(), "nobody has it");
    // A request of the application goes nowhere.
    let numbers = waited(ELSEWHERE, vec![0], &["GET", "/shop/a"], b"").expect("an answer").numbers;
    assert_eq!(numbers[..2], [0, 502]);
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
    a_request_goes_to_another_server();
    std::fs::remove_dir_all(folder()).expect("the folder");
}
