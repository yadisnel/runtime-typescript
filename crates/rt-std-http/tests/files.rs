//! The files that a program answers with: how one opens, and what each request gets of it.

use std::cell::RefCell;
use std::fs::{self, File};
use std::path::PathBuf;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, UNIX_EPOCH};

use rt_abi::calls::{Answer, Asked, Buffer};
use rt_abi::request_entry::{Exchange, Received, rt_request_taken};
use rt_abi::turns::Owner;
use rt_http_proto::server::Response;
use rt_std_http::files::{Opened, marked, open, select};
use rt_std_http::request::{now, wait};
use rt_std_http::sending::{Sending, Taken};

const FILE: i64 = 6;
const READ: i64 = 7;
const BYTES: i64 = 8;
const STREAM: i64 = 9;
const WRITE: i64 = 10;
const FINISH: i64 = 11;
const ENCODE: i64 = 12;
const SQUEEZE: i64 = 13;
const LEAVE: i64 = 14;
const TIME: u64 = 784_111_777;
const DATE: &str = "Sun, 06 Nov 1994 08:49:37 GMT";
/// The nanoseconds of [`TIME`] and the length, in hexadecimal.
const TAG: &str = "\"ae1b981bc490a00-a\"";

/// A folder of the test `name`, with a file of ten bytes that changed at [`TIME`].
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("rt-http-files-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("the folder");
        fs::write(folder.join("a.txt"), "0123456789").expect("the file");
        let file = File::options().write(true).open(folder.join("a.txt")).expect("the file");
        file.set_modified(UNIX_EPOCH + Duration::from_secs(TIME)).expect("its date");
        Self(folder)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().expect("a text").to_owned()
    }

    fn opened(&self) -> Opened {
        open(&self.path("a.txt")).expect("it opens")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pair(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

/// The answer of a program with a file.
fn response(status: u16, opened: &Opened) -> Response {
    let headers = vec![
        pair("content-type", "text/plain"),
        pair("content-security-policy", "default-src 'none'"),
        pair("ETag", &opened.tag),
        pair("last-modified", DATE),
        pair("Cache-Control", "public, max-age=31536000, immutable"),
        pair("expires", DATE),
        pair("x-a", "1"),
    ];
    Response { status, headers, body: Vec::new() }
}

fn header<'r>(response: &'r Response, name: &str) -> Option<&'r str> {
    let mut found = response.headers.iter().filter(|(own, _)| own.eq_ignore_ascii_case(name));
    let value = found.next().map(|(_, value)| value.as_str());
    assert!(found.next().is_none(), "{name} comes twice");
    value
}

#[test]
fn a_file_has_its_length_its_date_and_a_tag_of_both() {
    let folder = Folder::new("opened");
    let opened = folder.opened();
    assert_eq!((opened.length, opened.modified, opened.tag.as_str()), (10, 784_111_777, TAG));
    fs::write(folder.path("new.txt"), "").expect("the file");
    let new = open(&folder.path("new.txt")).expect("it opens");
    assert!(new.tag.starts_with("W/\"") && new.tag.ends_with("-0\""), "{}", new.tag);
}

#[test]
fn what_is_no_file_does_not_open() {
    let folder = Folder::new("refused");
    let code = |path: &str| open(path).expect_err("no file").code();
    assert_eq!(code(&folder.path("none")), "ENOENT");
    assert_eq!(code(&folder.path("")), "EISDIR");
    assert_eq!(code("/dev/null"), "EINVAL");
}

#[test]
fn a_request_gets_the_file_or_a_part_of_it() {
    let folder = Folder::new("parts");
    let opened = folder.opened();
    for (headers, status, part, range) in [
        (vec![], 200, (0, 10), None),
        (vec![pair("Range", "bytes=2-4")], 206, (2, 3), Some("bytes 2-4/10")),
        (vec![pair("range", "bytes=2-4"), pair("if-range", TAG)], 206, (2, 3), Some("bytes 2-4/10")),
        (vec![pair("range", "bytes=2-4"), pair("if-range", "\"other\"")], 200, (0, 10), None),
        (vec![pair("if-none-match", "\"other\"")], 200, (0, 10), None),
    ] {
        let mut answer = response(200, &opened);
        let body = select(&mut answer, Some(&opened), ("GET", &headers)).expect("some bytes");
        assert_eq!((answer.status, (body.first, body.length)), (status, part), "{headers:?}");
        assert_eq!((header(&answer, "content-range"), header(&answer, "accept-ranges")), (range, Some("bytes")));
        assert_eq!(header(&answer, "content-type"), Some("text/plain"));
    }
}

#[test]
fn a_request_that_gets_no_byte_has_no_header_of_them() {
    let folder = Folder::new("none");
    let opened = folder.opened();
    for (headers, status, kind) in [
        (vec![pair("if-none-match", TAG)], 304, None),
        (vec![pair("if-modified-since", DATE)], 304, None),
        (vec![pair("if-match", "\"other\"")], 412, Some("application/problem+json")),
        (vec![pair("range", "bytes=10-")], 416, Some("application/problem+json")),
    ] {
        let mut answer = response(200, &opened);
        assert!(select(&mut answer, Some(&opened), ("GET", &headers)).is_none(), "{headers:?}");
        assert_eq!((answer.status, header(&answer, "content-type")), (status, kind), "{headers:?}");
        assert_eq!(answer.body.is_empty(), status == 304);
        assert_eq!(header(&answer, "x-a"), Some("1"));
        // A cache may keep that the client has the file, and not a problem.
        for name in ["etag", "last-modified", "cache-control", "expires"] {
            assert_eq!(header(&answer, name).is_some(), status == 304, "{name} of {status}");
        }
        assert_eq!(header(&answer, "content-security-policy"), Some("default-src 'none'"));
        assert_eq!(header(&answer, "content-range"), (status == 416).then_some("bytes */10"));
    }
}

#[test]
fn an_answer_with_another_status_has_the_whole_file() {
    let folder = Folder::new("status");
    let opened = folder.opened();
    let mut answer = response(404, &opened);
    let headers = [pair("range", "bytes=2-4"), pair("if-none-match", TAG)];
    let body = select(&mut answer, Some(&opened), ("GET", &headers)).expect("some bytes");
    assert_eq!((answer.status, body.first, body.length), (404, 0, 10));
}

#[test]
fn a_file_that_the_request_does_not_have_is_an_error() {
    let mut answer = Response { status: 200, headers: vec![pair("x-a", "1"), pair(":body", "x")], body: Vec::new() };
    assert_eq!(marked(&mut answer), Some(usize::MAX));
    assert_eq!((answer.headers.len(), marked(&mut answer)), (1, None));
    assert!(select(&mut answer, None, ("GET", &[])).is_none());
    assert_eq!(answer.status, 500);
}

fn asked(id: i64, path: &str) -> Result<Answer, Answer> {
    ended(Asked { operation: FILE, numbers: vec![id], texts: vec![path.to_owned()], ..Asked::default() })
}

fn read(id: i64, place: i64, first: i64) -> Result<Answer, Answer> {
    ended(Asked { operation: READ, numbers: vec![id, place, first], ..Asked::default() })
}

fn bytes(answer: &Answer) -> &[u8] {
    let [Buffer::Outside(bytes)] = &answer.bytes[..] else { panic!("{answer:?}") };
    bytes
}

fn ended(asked: Asked) -> Result<Answer, Answer> {
    match pin!(wait(asked)).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(ended) => ended,
        Poll::Pending => panic!("it waits only in a server"),
    }
}

#[test]
fn a_program_opens_files_for_its_request() {
    let folder = Folder::new("asked");
    let exchange = Exchange::new(Received::default(), Owner::request());
    exchange.offer();
    let id = rt_request_taken();
    for place in [0, 1] {
        let answer = asked(id, &folder.path("a.txt")).expect("it opens");
        assert_eq!(answer.numbers, [place, 10]);
        assert_eq!(answer.texts, [TAG, DATE, "text/plain; charset=utf-8"]);
    }
    assert_eq!(exchange.kept::<Opened>(1).map(|opened| opened.length), Some(10));
    assert!(exchange.kept::<Opened>(2).is_none() && exchange.kept::<String>(0).is_none());
    assert_eq!(bytes(&read(id, 1, 4).expect("some bytes")), b"456789");
    assert_eq!(bytes(&read(id, 1, 10).expect("the end")), b"");
    for (place, first) in [(2, 0), (-1, 0), (0, -1)] {
        assert_eq!(read(id, place, first).expect_err("no file").texts[1], "EBADF");
    }
    let path = folder.path("none");
    let refused = asked(id, &path).expect_err("there is none");
    assert_eq!((refused.numbers, &refused.texts[1..]), (vec![2], &["ENOENT".to_owned(), path, "stat".to_owned()][..]));
    drop(exchange);
    let late = asked(id, &folder.path("a.txt")).expect_err("the request is forgotten");
    assert!(late.numbers.is_empty() && late.texts.is_empty());
}

#[test]
fn a_request_of_no_server_gets_the_bytes() {
    let folder = Folder::new("alone");
    let answer = asked(0, &folder.path("a.txt")).expect("it opens");
    assert_eq!((&answer.numbers[..], bytes(&answer)), (&[0, 10][..], &b"0123456789"[..]));
    assert_eq!(answer.texts[0], TAG);
}

fn of(operation: i64, numbers: Vec<i64>, bytes: &[u8]) -> Asked {
    Asked { operation, numbers, bytes: vec![bytes.to_vec()], ..Asked::default() }
}

#[test]
fn a_program_leaves_bytes_and_a_body_in_chunks() {
    let exchange = Exchange::new(Received::default(), Owner::request());
    exchange.offer();
    let id = rt_request_taken();
    assert_eq!(now(of(BYTES, vec![id], b"\xff\0")).expect("a place").numbers, [0]);
    assert_eq!(exchange.kept::<RefCell<Vec<u8>>>(0).expect("some bytes").take(), b"\xff\0");
    assert_eq!(now(of(STREAM, vec![id], b"")).expect("a place").numbers, [1]);
    assert!(exchange.is_streaming());
    let write = |place| ended(of(WRITE, vec![id, place], b"a")).expect("an answer").numbers;
    assert_eq!((write(1), write(0), write(9)), (vec![1], vec![0], vec![0]));
    let sending = exchange.kept::<Sending>(1).expect("a body");
    let take = || sending.poll_take(&Context::from_waker(Waker::noop()));
    assert_eq!(take(), Poll::Ready(Taken::Chunk(b"a".to_vec())));
    now(of(FINISH, vec![id, 9, 1], b"")).expect("nothing");
    assert!(exchange.is_streaming());
    now(of(FINISH, vec![id, 1, 1], b"")).expect("nothing");
    assert_eq!((take(), exchange.is_streaming()), (Poll::Ready(Taken::End(true)), false));
    drop(exchange);
    assert!(now(of(BYTES, vec![id], b"a")).is_err() && now(of(STREAM, vec![id], b"")).is_err());
}

#[test]
fn a_program_encodes_a_body() {
    let begin = |name: &str| {
        let texts = vec![name.to_owned()];
        now(Asked { operation: ENCODE, numbers: vec![0, 6], texts, ..Asked::default() })
    };
    let gzip = begin("gzip").expect("a coding").numbers[0];
    let answer = now(of(SQUEEZE, vec![0, gzip, 2], b"text")).expect("some bytes");
    let [Buffer::Outside(bytes)] = &answer.bytes[..] else { panic!("{answer:?}") };
    assert_eq!(rt_deflate::gzip::decompress(bytes).expect("a member"), b"text");
    let left = begin("zstd").expect("a coding").numbers[0];
    now(of(LEAVE, vec![0, left], b"")).expect("nothing");
    assert_eq!(now(of(SQUEEZE, vec![0, left, 2], b"text")).expect("no bytes").numbers, [0]);
    assert!(begin("deflate").is_err());
}
