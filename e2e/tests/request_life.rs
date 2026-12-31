//! A request after its answer, without its client and out of time, asked from outside.

#![cfg(target_os = "linux")]

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// More than the time that `requestTimeout` gives and than the work of `/work`.
const WAIT: Duration = Duration::from_millis(600);
/// How long the start of a page may take.
const PATIENCE: Duration = Duration::from_secs(10);

/// A server of Redis that takes its time to give each value.
fn slow_store() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let address = listener.local_addr().expect("its address");
    std::thread::spawn(move || {
        while let Ok((stream, _)) = listener.accept() {
            std::thread::spawn(move || {
                let lines = BufReader::new(&stream).lines().map_while(Result::ok);
                for line in lines {
                    let answer = match line.as_str() {
                        "HELLO" => "+OK\r\n",
                        "GET" => {
                            sleep(WAIT);
                            "+kept\r\n"
                        }
                        _ => continue,
                    };
                    if (&stream).write_all(answer.as_bytes()).is_err() {
                        return;
                    }
                }
            });
        }
    });
    address
}

/// The value that several requests wait for does not end with the one that asked for it first.
#[test]
fn a_request_that_ends_leaves_what_others_wait_for() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("request-life", &folder.join("request-life-shared"));
    let store = format!("redis://{}", slow_store());
    let server = Server::start(&program, &[("RT_CORES", "1"), ("STORE", &store)]);
    let mut first = Client::connect(server.address);
    first.send(b"GET /shared HTTP/1.1\r\nhost: localhost\r\n\r\n");
    sleep(WAIT / 4);
    let address = server.address;
    let second = std::thread::spawn(move || Client::connect(address).get("/shared"));
    sleep(WAIT / 4);
    drop(first);
    let answer = second.join().expect("the answer of the second");
    assert_eq!((answer.status, answer.body.as_str()), (200, "kept"));
    let ended = server.stop();
    assert_eq!((ended.code, ended.errors.contains("The client has left")), (Some(0), false), "{}", ended.errors);
}

#[test]
fn a_request_works_after_its_answer_and_knows_when_nobody_waits() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("request-life", &folder.join("request-life"));
    // One core, so that every request finds the notes of the others.
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);

    assert_eq!(client.get("/work").body, "before the work");
    assert_eq!(client.get("/notes").body, "", "the answer does not wait for the work");
    sleep(WAIT);
    assert_eq!(client.get("/notes").body, "worked", "nobody aborts the signal of a request that ends well");

    assert_eq!(client.get("/long-work").body, "before the work");
    sleep(WAIT);
    assert_eq!(client.get("/notes").body, "long work: TimeoutError");

    let begin = Instant::now();
    assert_eq!(client.get("/late").status, 504);
    assert!((WAIT / 4..WAIT * 2).contains(&begin.elapsed()), "{:?}", begin.elapsed());
    assert_eq!(client.get("/notes").body, "late: TimeoutError");

    let mut other = Client::connect(server.address);
    other.send(b"GET /left HTTP/1.1\r\nhost: localhost\r\n\r\n");
    sleep(WAIT / 4);
    drop(other);
    sleep(WAIT / 4);
    assert_eq!(client.get("/notes").body, "left: AbortError");

    // The start of the page has gone, and one of its parts waits.
    let mut reader = TcpStream::connect(server.address).expect("the server takes the connection");
    reader.set_read_timeout(Some(PATIENCE)).expect("a limit for the wait");
    reader.write_all(b"GET /page HTTP/1.1\r\nhost: localhost\r\n\r\n").expect("the server reads");
    let mut start = Vec::new();
    while !String::from_utf8_lossy(&start).contains("first") {
        let mut part = [0; 1024];
        let count = reader.read(&mut part).expect("the start of the page");
        assert_ne!(count, 0, "{}", String::from_utf8_lossy(&start));
        start.extend_from_slice(&part[..count]);
    }
    assert_eq!(client.get("/notes").body, "", "the client is still there");
    drop(reader);
    sleep(WAIT / 4);
    assert_eq!(client.get("/notes").body, "page: AbortError");

    assert_eq!(client.get("/failed-work").body, "before the failure");
    sleep(WAIT);
    assert_eq!(client.get("/notes").status, 200, "the server goes on");
    let ended = server.stop();
    assert_eq!(ended.code, Some(0));
    assert!(ended.errors.contains("the work failed"), "{}", ended.errors);
    assert!(!ended.errors.contains("The client has left"), "{}", ended.errors);
}
