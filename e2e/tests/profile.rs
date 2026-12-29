//! The profile of the cores of a server that works (053 FR-013).

#![cfg(target_os = "linux")]

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use rt_deflate::gzip::decompress;
use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// The status and the body of a `GET` of `path`.
fn get(address: SocketAddr, path: &str) -> (String, Vec<u8>) {
    let mut stream = TcpStream::connect(address).expect("a connection");
    write!(stream, "GET {path} HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\r\n").expect("a request");
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).expect("an answer");
    let end = answer.windows(4).position(|part| part == b"\r\n\r\n").expect("a head");
    let head = String::from_utf8(answer[..end].to_vec()).expect("a text");
    (head.lines().next().expect("a status").to_owned(), answer[end + 4..].to_vec())
}

fn has(bytes: &[u8], text: &str) -> bool {
    bytes.windows(text.len()).any(|part| part == text.as_bytes())
}

// covers 053/FR-013
#[test]
fn a_profile_names_the_function_that_takes_the_cpu() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let settings = "\n[observability]\nprofiling = true\n";
    let program = Toolchain::install(folder).program_set("metrics", &folder.join("profile"), settings);
    let server = Server::start(&program, &[("RT_CORES", "2")]);
    let address = server.address;
    let is_done = AtomicBool::new(false);
    let (first, second) = thread::scope(|scope| {
        scope.spawn(|| {
            let mut client = Client::connect(address);
            while !is_done.load(Ordering::Relaxed) {
                assert_eq!(client.get("/busy/2000000").status, 200);
            }
        });
        let first = scope.spawn(move || get(address, "/_rt/debug/profile?seconds=3"));
        thread::sleep(std::time::Duration::from_secs(1));
        let second = get(address, "/_rt/debug/profile?seconds=1");
        let first = first.join().expect("a profile");
        is_done.store(true, Ordering::Relaxed);
        (first, second)
    });
    assert_eq!(first.0, "HTTP/1.1 200 OK", "{}", String::from_utf8_lossy(&first.1));
    assert!(second.0.starts_with("HTTP/1.1 409 "), "{}", second.0);
    let heap = get(address, "/_rt/debug/heap");
    assert_eq!(heap.0, "HTTP/1.1 200 OK");
    for text in ["{\"cores\":[{\"core\":0,", "{\"core\":1,", "\"name\":\"string\"", "\"retained\":"] {
        assert!(has(&heap.1, text), "no {text} in {}", String::from_utf8_lossy(&heap.1));
    }
    let profile = decompress(&first.1).expect("gzip");
    for name in ["mixedDigits", "src/routes/busy/[rounds].ts", "nanoseconds"] {
        assert!(has(&profile, name), "no {name} in the profile");
    }
}
