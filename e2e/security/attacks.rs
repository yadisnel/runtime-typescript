//! The attacks that a server of rt stops with its usual settings, sent from outside (056 FR-002).

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use rt_e2e::client::{Answer, Client};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// `limits.header_timeout` of the program.
const HEADER_TIMEOUT: Duration = Duration::from_millis(500);
/// `limits.body` of a program that does not set it.
const USUAL_BODY: usize = 1 << 20;
/// `limits.headers`, the same.
const USUAL_HEADERS: usize = 64 << 10;

static PROGRAM: LazyLock<PathBuf> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    Toolchain::install(folder).program("attacked", &folder.join("attacked"))
});

thread_local! {
    /// The server of a test, which ends with the thread of the test.
    static SERVER: Server = Server::start(&PROGRAM, &[]);
}

fn client() -> Client {
    Client::connect(SERVER.with(|server| server.address))
}

fn get(path: &str) -> Answer {
    client().get(path)
}

/// What a connection of its own answers to `bytes`, and whether it goes on after that.
fn answered(bytes: &str) -> (u16, bool) {
    let mut client = client();
    client.send(bytes.as_bytes());
    let status = client.answer().status;
    (status, !client.is_closed())
}

// covers 056/FR-002
#[test]
fn a_page_shows_as_text_what_a_request_gives() {
    let answer = get("/page?given=%22%3E%3Cscript%3Ealert(1)%3C/script%3E%27%26");
    let text = "&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;&#39;&amp;";
    assert_eq!(answer.body, format!("<p title=\"{text}\">{text}</p>"));
    let policy = answer.header("content-security-policy").unwrap_or_default();
    // The attribute `style` runs nothing, so the policy lets a page have it, and it has no other exception.
    let scripts = "script-src 'self'; style-src 'self'; style-src-attr 'unsafe-inline';";
    assert!(policy.contains(scripts) && policy.matches("unsafe").count() == 1, "{policy}");
    assert_eq!(answer.header("x-content-type-options"), Some("nosniff"));
}

// covers 056/FR-002
#[test]
fn another_site_cannot_put_an_answer_in_a_frame() {
    for path in ["/page", "/none"] {
        let answer = get(path);
        assert_eq!(answer.header("x-frame-options"), Some("SAMEORIGIN"), "{path}");
        let policy = answer.header("content-security-policy").unwrap_or_default();
        assert!(policy.ends_with("; frame-ancestors 'self'"), "{path}: {policy}");
    }
}

// covers 056/FR-002
#[test]
fn a_redirect_does_not_leave_the_site() {
    let inside = get("/go?given=/page");
    let location = inside.header("location").unwrap_or_default();
    assert!(inside.status == 302 && location.ends_with("/page"), "{inside:?}");
    for outside in
        ["https://evil.example", "//evil.example", "/%5Cevil.example", "javascript:alert(1)", "%09//evil.example"]
    {
        let answer = get(&format!("/go?given={outside}"));
        assert_eq!((answer.status, answer.header("location")), (500, None), "{outside}");
    }
}

// covers 056/FR-002
#[test]
fn what_a_request_gives_adds_no_header() {
    assert_eq!(get("/header?given=one").header("x-given"), Some("one"));
    for given in ["a%0D%0Aset-cookie:%20b=c", "a%0Ab:%20c", "a%0Db", "a%00b"] {
        let answer = get(&format!("/header?given={given}"));
        assert_eq!((answer.status, answer.header("x-given")), (500, None), "{given}");
        assert_eq!(answer.header("set-cookie"), None, "{given}");
        let cookie = get(&format!("/session?given={given}"));
        assert_eq!(cookie.headers.iter().filter(|(name, _)| name == "set-cookie").count(), 1, "{given}");
        assert_eq!(cookie.header("b"), None, "{given}");
    }
}

// covers 056/FR-002
#[test]
fn a_script_cannot_read_the_cookie_of_a_session() {
    let answer = get("/session?given=a;%20Domain=evil.example");
    let expected = "session=a%3B%20Domain%3Devil.example; Path=/; HttpOnly; Secure; SameSite=Lax";
    assert_eq!(answer.header("set-cookie"), Some(expected));
}

// covers 056/FR-002
#[test]
fn a_message_with_two_readings_ends_its_connection() {
    let hidden = "GET /page HTTP/1.1\r\nhost: localhost\r\n\r\n";
    for fields in [
        "content-length: 4\r\ntransfer-encoding: chunked\r\n",
        "content-length: 4\r\ncontent-length: 5\r\n",
        "content-length: +4\r\n",
        "transfer-encoding: chunked, identity\r\n",
        "transfer-encoding : chunked\r\n",
        "x: y\r\n transfer-encoding: chunked\r\n",
    ] {
        let request = format!("POST / HTTP/1.1\r\nhost: localhost\r\n{fields}\r\n0\r\n\r\n{hidden}");
        assert_eq!(answered(&request), (400, false), "{fields:?}");
    }
    for request in ["GET / HTTP/1.1\r\n\r\n", "GET / HTTP/1.1\r\nhost: a\r\nhost: b\r\n\r\n"] {
        assert_eq!(answered(request), (400, false), "{request:?}");
    }
}

// covers 056/FR-002
#[test]
fn a_message_over_the_limits_is_refused() {
    let length = USUAL_BODY + 1;
    let body = format!("POST / HTTP/1.1\r\nhost: localhost\r\ncontent-length: {length}\r\n\r\n");
    assert_eq!(answered(&body), (413, false), "before its body comes");
    let start = "GET / HTTP/1.1\r\nhost: localhost\r\nx: ";
    let head = format!("{start}{}", "y".repeat(USUAL_HEADERS + 1 - start.len()));
    assert_eq!(answered(&head), (431, false), "before its headers end");
}

// covers 056/FR-002
#[test]
fn a_client_that_sends_its_headers_slowly_loses_its_connection() {
    let mut slow = client();
    let begin = Instant::now();
    slow.send(b"GET /page HTTP/1.1\r\nhost: localhost\r\n");
    assert!(slow.is_closed());
    let waited = begin.elapsed();
    assert!((HEADER_TIMEOUT / 2..HEADER_TIMEOUT * 4).contains(&waited), "{waited:?}");
    assert_eq!(get("/page").status, 200, "the others go on");
}
