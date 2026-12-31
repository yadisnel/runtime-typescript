//! What `rt:http` gives the handlers and the folders of an application, asked from outside: the context, the answers, the
//! cookies, the files, the middleware, and the settings of `rt.toml` for the headers and the log.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use rt_deflate::gzip::decompress;
use rt_e2e::client::{Answer, Client};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const TRACE: &str = "0af7651916cd43dd8448eb211c80319c";
const APP: &str = "https://app.example.com";
const LETTERS: &str = "abcdefghij";
/// Bytes that no buffer of a connection has at once.
const LARGE: usize = 5 << 20;

fn program() -> &'static Path {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
        Toolchain::install(folder).program("served", &folder.join("served"))
    })
}

/// The files that a test serves, in a folder of its own.
fn files(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("served-{name}"));
    fs::create_dir_all(folder.join("more")).expect("the folder");
    let write = |path: &str, bytes: &[u8]| fs::write(folder.join(path), bytes).expect("the file");
    write("letters.txt", LETTERS.as_bytes());
    write(".hidden", b"secret");
    write("more/a & b.txt", b"ab");
    write("large.bin", &large());
    folder
}

fn large() -> Vec<u8> {
    (0..LARGE).map(|at| u8::try_from(at % 251).expect("a byte")).collect()
}

/// The program with one core, which counts the requests of every client.
fn started(name: &str) -> Server {
    let folder = files(name);
    Server::start(program(), &[("RT_CORES", "1"), ("FILES", folder.to_str().expect("UTF-8"))])
}

/// Sends a request with `headers`, each one with its end, and `body`.
fn ask(client: &mut Client, line: &str, headers: &str, body: &str) -> Answer {
    let length = if body.is_empty() { String::new() } else { format!("content-length: {}\r\n", body.len()) };
    client.send(format!("{line} HTTP/1.1\r\nhost: localhost\r\n{headers}{length}\r\n{body}").as_bytes());
    client.answer()
}

/// Every value of the header `name`, in order.
fn values<'a>(answer: &'a Answer, name: &str) -> Vec<&'a str> {
    answer.headers.iter().filter(|(own, _)| own == name).map(|(_, value)| value.as_str()).collect()
}

fn type_of(answer: &Answer) -> &str {
    answer.header("content-type").unwrap_or_default()
}

#[test]
fn a_handler_reads_its_request() {
    let server = started("requests");
    let mut client = Client::connect(server.address);
    let from =
        "x-forwarded-for: 198.51.100.1, 203.0.113.9\r\nx-forwarded-proto: https\r\nx-forwarded-host: shop.example\r\n";
    let headers = format!("{from}traceparent: 00-{TRACE}-b7ad6b7169203331-01\r\nuser-agent: test\r\nx-reader: ada\r\n");
    let answer = ask(&mut client, "GET /requests/7?page=3", &headers, "");
    let expected = format!(
        r#"{{"id":7,"page":3,"method":"GET","url":"https://shop.example/requests/7?page=3","agent":"test","ip":"203.0.113.9","trace":"{TRACE}","reader":"ada","isSame":true,"isAborted":false}}"#
    );
    assert_eq!((answer.status, answer.body), (200, expected));

    let own = client.get("/requests/8").body;
    assert!(own.contains(r#""page":1"#) && own.contains(r#""ip":"127.0.0.1""#), "{own}");
    assert!(own.contains(r#""agent":null"#) && own.contains(r#""reader":"nobody""#), "{own}");
    assert!(!own.contains(r#""trace":"""#) && !own.contains(TRACE), "a request without a trace begins one: {own}");

    assert_eq!(client.get("/requests/seven").status, 404);
    let query = client.get("/requests/7?page=many");
    assert_eq!((query.status, type_of(&query)), (400, "application/problem+json"), "{}", query.body);
    assert!(query.body.contains("page"), "{}", query.body);

    let json = "content-type: application/json\r\n";
    let made = ask(&mut client, "POST /requests/7", json, r#"{"title":"año","count":2}"#);
    assert_eq!((made.status, made.body.as_str()), (201, r#"{"id":7,"title":"año","next":3}"#));
    let form = "content-type: application/x-www-form-urlencoded\r\n";
    let made = ask(&mut client, "POST /requests/7", form, "title=a+b&count=4");
    assert_eq!((made.status, made.body.as_str()), (201, r#"{"id":7,"title":"a b","next":5}"#));
    let wrong = ask(&mut client, "POST /requests/7", json, r#"{"title":"a","count":"two"}"#);
    assert_eq!((wrong.status, type_of(&wrong)), (400, "application/problem+json"), "{}", wrong.body);
    assert!(wrong.body.contains("count"), "{}", wrong.body);
    assert_eq!(ask(&mut client, "POST /requests/7", "content-type: text/plain\r\n", "title").status, 415);
    assert_eq!(server.stop().code, Some(0));
}

fn redirects(client: &mut Client) {
    let here = client.get("/answers/here");
    assert_eq!((here.status, here.header("location")), (302, Some("http://localhost/answers/text?a=%C3%B1")));
    let known = client.get("/answers/known");
    assert_eq!((known.status, known.header("location")), (308, Some("https://example.com/")));
    let away = client.get("/answers/away");
    assert_eq!((away.status, away.header("location")), (500, None), "no request leads to another place");
}

#[test]
fn a_handler_answers_and_the_settings_protect_it() {
    let server = started("answers");
    let mut client = Client::connect(server.address);
    let text = client.get("/answers/text");
    assert_eq!((text.status, type_of(&text), text.body.as_str()), (200, "text/plain; charset=utf-8", "año"));
    assert_eq!(values(&text, "x-part").join(", "), "1, 2");
    // Those of `[security]`, and the ones that it does not name.
    for (name, value) in [
        ("content-security-policy", "default-src 'none'; script-src 'self'"),
        ("x-frame-options", "DENY"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "strict-origin-when-cross-origin"),
        ("cross-origin-opener-policy", "same-origin"),
    ] {
        assert_eq!(text.header(name), Some(value), "{name}");
    }

    let nonces = [(); 2].map(|()| {
        let page = client.get("/answers/page");
        assert_eq!(type_of(&page), "text/html; charset=utf-8");
        let nonce = page.body.split('"').nth(1).expect("a nonce").to_owned();
        let policy = format!("default-src 'none'; script-src 'self' 'nonce-{nonce}'");
        assert_eq!(page.header("content-security-policy"), Some(policy.as_str()));
        nonce
    });
    assert_ne!(nonces[0], nonces[1], "each request has its own");

    let parts = client.get("/answers/parts");
    assert_eq!((parts.header("transfer-encoding"), parts.body.as_str()), (Some("chunked"), "one two"));
    let status = client.get("/answers/status");
    assert_eq!((status.status, status.body.as_str()), (418, "short and stout"));
    let empty = client.get("/answers/empty");
    assert_eq!((empty.status, empty.body.as_str()), (204, ""));
    let missing = client.get("/answers/none");
    assert_eq!((missing.status, missing.body.as_str()), (404, "Not Found"));
    let refused = client.get("/answers/refused");
    assert_eq!((refused.status, refused.header("x-by")), (409, Some("the handler")));
    assert!(refused.body.contains("It is taken"), "{}", refused.body);
    redirects(&mut client);

    let cookies = ask(&mut client, "GET /cookies", "cookie: a=1; old=x; b=%C3%B1\r\n", "");
    assert_eq!(cookies.body, "a=1|old=x|b=ñ then dark blue undefined");
    let expected = [
        "theme=dark%20blue; Path=/; HttpOnly; Secure; SameSite=Lax",
        "seen=1; Path=/cookies; Secure; SameSite=Strict",
        "old=; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT; HttpOnly; Secure; SameSite=Lax",
    ];
    assert_eq!(values(&cookies, "set-cookie"), expected);
    assert_eq!(server.stop().code, Some(0));
}

#[test]
fn a_folder_of_files_is_served() {
    let server = started("files");
    let mut client = Client::connect(server.address);
    let whole = client.get("/files/letters.txt");
    assert_eq!((whole.status, type_of(&whole), whole.body.as_str()), (200, "text/plain; charset=utf-8", LETTERS));
    assert_eq!((whole.header("cache-control"), whole.header("accept-ranges")), (Some("no-cache"), Some("bytes")));
    let tag = whole.header("etag").expect("a tag");
    let part = ask(&mut client, "GET /files/letters.txt", "range: bytes=2-4\r\n", "");
    assert_eq!((part.status, part.body.as_str()), (206, "cde"));
    assert_eq!(part.header("content-range"), Some("bytes 2-4/10"));
    assert_eq!(ask(&mut client, "GET /files/letters.txt", "range: bytes=10-\r\n", "").status, 416);
    let (answer, bytes) = client.get_bytes("/files/large.bin");
    assert!(answer.status == 200 && bytes == large(), "{}: {} bytes", answer.status, bytes.len());

    let listing = client.get("/files/more");
    assert_eq!(type_of(&listing), "text/html; charset=utf-8");
    assert!(listing.body.contains(r#"<a href="/files/more/a%20%26%20b.txt">a &amp; b.txt</a>"#), "{}", listing.body);
    assert_eq!(client.get("/files/more/a%20%26%20b.txt").body, "ab");
    for path in ["/files/.hidden", "/files/none", "/files/more/..%2f.hidden", "/files/letters.txt/"] {
        let refused = client.get(path);
        assert!(refused.status == 404 && !refused.body.contains("secret"), "{path}: {refused:?}");
    }
    let written = ask(&mut client, "POST /files/letters.txt", "", "x");
    assert_eq!((written.status, written.header("allow")), (405, Some("GET, HEAD, OPTIONS")));

    let download = client.get("/download");
    assert_eq!(download.header("content-disposition"), Some("attachment; filename*=UTF-8''a%C3%B1o.txt"));
    assert_eq!(download.body, LETTERS);
    let known = format!("GET /files/letters.txt HTTP/1.1\r\nhost: localhost\r\nif-none-match: {tag}\r\n\r\n");
    client.send(known.as_bytes());
    // The answer has no body, so what comes next is the answer to another request.
    client.send(b"GET /answers/status HTTP/1.1\r\nhost: localhost\r\n\r\n");
    let (known, next) = (client.answer(), client.answer());
    assert_eq!((known.status, known.body.as_str(), next.status), (304, "", 418));
    assert_eq!(server.stop().code, Some(0));
}

fn origins(client: &mut Client) {
    let origin = format!("origin: {APP}\r\n");
    let read = ask(client, "GET /shared?short", &origin, "");
    assert_eq!(read.header("access-control-allow-origin"), Some(APP));
    assert_eq!(read.header("access-control-allow-credentials"), Some("true"));
    assert_eq!(read.header("access-control-expose-headers"), Some("x-total"));
    assert!(values(&read, "vary").join(", ").contains("origin"), "{read:?}");
    let asked = format!("{origin}access-control-request-method: PUT\r\naccess-control-request-headers: x-a\r\n");
    let preflight = ask(client, "OPTIONS /shared", &asked, "");
    assert_eq!((preflight.status, preflight.body.as_str()), (204, ""));
    let methods = preflight.header("access-control-allow-methods").expect("the methods");
    assert!(methods.contains("PUT"), "{methods}");
    assert_eq!(preflight.header("access-control-allow-headers"), Some("x-a"));
    assert_eq!(preflight.header("access-control-max-age"), Some("600"));
    for line in ["GET /shared?short", "OPTIONS /shared"] {
        let other = asked.replace(APP, "https://other.example");
        let answer = ask(client, line, &other, "");
        assert_eq!(answer.header("access-control-allow-origin"), None, "{line}");
    }
}

fn codings(client: &mut Client) {
    let plain = client.get("/shared");
    assert_eq!((plain.header("content-encoding"), plain.body.len()), (None, 7000));
    client.send(b"GET /shared HTTP/1.1\r\nhost: localhost\r\naccept-encoding: br, gzip;q=0.5\r\n\r\n");
    let (coded, bytes) = client.answer_of_bytes();
    assert_eq!(coded.header("content-encoding"), Some("gzip"), "the folder gives no other");
    assert!(values(&coded, "vary").join(", ").contains("accept-encoding"), "{coded:?}");
    assert!(bytes.len() < 700, "{} bytes", bytes.len());
    assert_eq!(decompress(&bytes).expect("a gzip"), plain.body.as_bytes());
    let short = ask(client, "GET /shared?short", "accept-encoding: gzip\r\n", "");
    assert_eq!((short.header("content-encoding"), short.body.as_str()), (None, "shared "));
    // The folder has its own headers.
    assert_eq!(short.header("content-security-policy"), None);
    assert_eq!(short.header("x-frame-options"), Some("SAMEORIGIN"));
    assert_eq!(short.header("referrer-policy"), Some("no-referrer"));
}

fn limits(server: &Server) {
    let mut client = Client::connect(server.address);
    let of = |address: &str| format!("x-forwarded-for: {address}\r\n");
    for (address, status) in
        [("203.0.113.1", 200), ("203.0.113.1", 200), ("203.0.113.1", 429), ("203.0.113.2", 200), ("203.0.113.1", 429)]
    {
        let answer = ask(&mut client, "GET /limited", &of(address), "");
        assert_eq!(answer.status, status, "{address}");
        let wait = answer.header("retry-after").map(|seconds| seconds.parse::<u32>().expect("seconds"));
        assert!(wait.map_or(status == 200, |seconds| (1..=1800).contains(&seconds)), "{wait:?}");
    }
    let fits = ask(&mut client, "POST /small", "", "12345678");
    assert_eq!((fits.status, fits.body.as_str()), (200, "12345678"));
    assert_eq!(client.get("/small").status, 504, "the folder gives little time");
    // The server may close the connection of a body that it does not read.
    let mut other = Client::connect(server.address);
    assert_eq!(ask(&mut other, "POST /small", "", "123456789").status, 413);
}

#[test]
fn the_middleware_of_a_folder_and_the_log_say_what_they_do() {
    let server = started("folders");
    let mut client = Client::connect(server.address);
    origins(&mut client);
    codings(&mut client);
    limits(&server);
    assert_eq!(client.get("/shared?short&quiet").status, 200);
    assert_eq!(client.get("/requests/7").status, 200);
    assert_eq!(client.get("/nowhere").status, 404);

    let ended = server.stop();
    assert_eq!(ended.code, Some(0));
    let lines: Vec<&str> = ended.errors.lines().filter(|line| line.contains(r#""msg":"request""#)).collect();
    let count = |parts: &[&str]| lines.iter().filter(|line| parts.iter().all(|part| line.contains(part))).count();
    // Seven requests of the folder, and one more that asked for no line.
    assert_eq!(count(&[r#""route":"/shared""#]), 7, "{}", ended.errors);
    assert_eq!(count(&[r#""route":"/shared""#, r#""level":"warn""#]), 7);
    assert_eq!(count(&[r#""level":"info""#, r#""method":"GET","route":"/requests/:id","status":200"#]), 1);
    assert_eq!(count(&[r#""path":"/nowhere","status":404"#]), 1);
    assert_eq!(count(&[r#""route":"/limited","status":429"#]), 2);
}
