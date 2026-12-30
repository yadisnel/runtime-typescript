//! A page with `prerender = "partial"`, asked from outside: its shell comes at once and what each request puts in its holes
//! comes after, in the same answer.

#![cfg(target_os = "linux")]

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// What `cart.tsx` waits before it gives the cart.
const WAIT: Duration = Duration::from_millis(500);
/// How long the core may take to make a page again.
const RENEWAL: Duration = Duration::from_secs(5);

/// What comes before the cart does, and all of the answer.
fn asked(address: SocketAddr, headers: &str) -> (String, Vec<u8>) {
    let mut stream = TcpStream::connect(address).expect("a connection");
    let request = format!("GET /cart HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n{headers}\r\n");
    let start = Instant::now();
    stream.write_all(request.as_bytes()).expect("a request");
    let mut all = Vec::new();
    let mut part = [0; 16 << 10];
    while !all.windows(4).any(|end| end == b"\r\n\r\n") || !String::from_utf8_lossy(&all).contains("One moment") {
        let length = stream.read(&mut part).expect("a part of the answer");
        assert_ne!(length, 0, "{}", String::from_utf8_lossy(&all));
        all.extend(&part[..length]);
    }
    assert!(start.elapsed() < WAIT, "the shell took {:?}", start.elapsed());
    let first = String::from_utf8_lossy(&all).into_owned();
    stream.read_to_end(&mut all).expect("the rest of the answer");
    assert!(start.elapsed() >= WAIT, "the cart took {:?}", start.elapsed());
    (first, all)
}

fn holes(address: SocketAddr) {
    for name in ["ana", "bo"] {
        let (first, all) = asked(address, &format!("cookie: name={name}\r\n"));
        assert!(first.contains("<h1>Cart</h1>") && !first.contains("The cart of"), "{first}");
        let all = String::from_utf8_lossy(&all);
        assert!(all.contains("The cart of") && all.contains(name), "{all}");
        assert!(all.contains("cache-control: private, no-cache"), "{all}");
    }
}

/// The compressed shell and what goes after it are one stream.
fn forms(client: &mut Client) {
    client.send(b"GET /cart HTTP/1.1\r\nhost: localhost\r\naccept-encoding: gzip\r\ncookie: name=eva\r\n\r\n");
    let (answer, bytes) = client.answer_of_bytes();
    assert_eq!(answer.header("content-encoding"), Some("gzip"), "{answer:?}");
    let plain = rt_deflate::gzip::decompress(&bytes).expect("a gzip");
    let plain = String::from_utf8(plain).expect("a text");
    assert!(plain.contains("<h1>Cart</h1>") && plain.contains("eva"), "{plain}");
}

/// A tag of the shell changes, and the core makes another one behind the answers.
fn tags(client: &mut Client) {
    let shown = |client: &mut Client| client.get("/cart").body.split("Offers").nth(1).map(|rest| rest[..40].to_owned());
    let before = shown(client);
    client.send(b"GET /cart HTTP/1.1\r\nhost: localhost\r\ncookie: buys=1\r\n\r\n");
    assert_eq!(client.answer().status, 200);
    let start = Instant::now();
    while shown(client) == before {
        assert!(start.elapsed() < RENEWAL, "the shell is still {before:?}");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_shell_of_a_page_comes_before_what_is_in_its_holes() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("stills", &folder.join("shells"));
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    holes(server.address);
    let mut client = Client::connect(server.address);
    forms(&mut client);
    tags(&mut client);
    assert_eq!(server.stop().code, Some(0));
}
