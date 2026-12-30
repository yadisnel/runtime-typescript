//! The pages that the build makes, asked from outside: from memory with their compressed forms, their tag and their
//! policy, for the parameters of `paths`, and made again behind the answers.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::{Answer, Client};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// The period of `news.tsx`.
const PERIOD: Duration = Duration::from_secs(1);

fn asked(client: &mut Client, path: &str, header: &str) -> (Answer, Vec<u8>) {
    client.send(format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n{header}\r\n\r\n").as_bytes());
    client.answer_of_bytes()
}

fn forms(client: &mut Client) {
    let plain = client.get("/");
    assert_eq!((plain.status, plain.header("content-type")), (200, Some("text/html; charset=utf-8")), "{plain:?}");
    assert_eq!(plain.header("cache-control"), Some("max-age=0, must-revalidate"));
    // The address of the site, and not the one of the request.
    assert!(plain.body.contains("href=\"https://shop.example/\""), "{}", plain.body);
    let mut tags = vec![plain.header("etag").expect("a tag").to_owned()];
    for (coding, length) in [("gzip", plain.body.len()), ("br", plain.body.len())] {
        let (answer, bytes) = asked(client, "/", &format!("accept-encoding: {coding}"));
        assert_eq!(answer.header("content-encoding"), Some(coding), "{answer:?}");
        assert!(bytes.len() < length, "{} of {length} in {coding}", bytes.len());
        if coding == "gzip" {
            assert_eq!(rt_deflate::gzip::decompress(&bytes).expect("a gzip"), plain.body.as_bytes());
        }
        tags.push(answer.header("etag").expect("a tag").to_owned());
    }
    for (tag, coding) in tags.iter().zip(["identity", "gzip", "br"]) {
        let (answer, bytes) = asked(client, "/", &format!("accept-encoding: {coding}\r\nif-none-match: {tag}"));
        assert_eq!((answer.status, bytes.len()), (304, 0), "{coding}: {answer:?}");
    }
    tags.sort();
    tags.dedup();
    assert_eq!(tags.len(), 3, "each form has its tag");
}

/// Everybody gets the same page, so its policy has the hashes of what is in it.
fn policy(client: &mut Client) {
    let answer = client.get("/");
    let policy = answer.header("content-security-policy").unwrap_or_default();
    assert!(policy.contains("'sha256-") && !policy.contains("'nonce-"), "{policy}");
    assert!(answer.body.contains("<style>") && !answer.body.contains("nonce"), "{}", answer.body);
}

fn parameters(client: &mut Client) {
    for (path, name) in [("/books/kindred", "kindred"), ("/books/the%20waves", "the waves")] {
        let first = client.get(path);
        assert!(first.body.contains(name) && first.header("etag").is_some(), "{first:?}");
        assert_eq!(client.get(path).body, first.body, "{path}");
    }
    // One that `paths` does not give is made for each request.
    let first = client.get("/books/other");
    assert!(first.body.contains("other") && first.header("etag").is_none(), "{first:?}");
    assert_ne!(client.get("/books/other").body, first.body);
}

fn renewals(client: &mut Client) {
    let start = Instant::now();
    let mut found: Vec<String> = Vec::new();
    while start.elapsed() < PERIOD * 7 / 2 {
        let answer = client.get("/news");
        assert_eq!(answer.status, 200, "{answer:?}");
        assert!(answer.body.contains("News "), "{}", answer.body);
        if found.last() != Some(&answer.body) {
            found.push(answer.body);
        }
        thread::sleep(Duration::from_millis(5));
    }
    // The core makes it at its first request and three times more. Its first one can be the same as that of the build.
    assert!((4..=5).contains(&found.len()), "{found:?}");
}

#[test]
fn a_site_answers_with_the_pages_of_its_build() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("stills", &folder.join("stills"));
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    forms(&mut client);
    policy(&mut client);
    parameters(&mut client);
    renewals(&mut client);
    assert_eq!(server.stop().code, Some(0));
}
