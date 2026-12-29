//! The errors that nobody catches, in a server that does as Sentry (053 FR-009, FR-010, SC-006).

#![cfg(target_os = "linux")]

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const PATIENCE: Duration = Duration::from_secs(10);

/// Gives the head and the body of each request that comes in `stream`, and answers it.
fn take(stream: TcpStream, came: &Sender<(String, String)>) {
    let mut stream = BufReader::new(stream);
    loop {
        let (mut head, mut length) = (String::new(), 0);
        while !head.ends_with("\r\n\r\n") {
            let mut line = String::new();
            if !stream.read_line(&mut line).is_ok_and(|read| read > 0) {
                return;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().expect("a length");
            }
            head.push_str(&line);
        }
        let mut body = vec![0; length];
        stream.read_exact(&mut body).expect("a whole body");
        came.send((head, String::from_utf8(body).expect("a text"))).expect("the test waits");
        stream.get_mut().write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n").expect("an answer");
    }
}

// covers 053/FR-009, 053/FR-010, 053/SC-006
#[test]
fn an_error_goes_to_the_tracker_without_what_says_who_the_client_is() {
    let tracker = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = tracker.local_addr().expect("an address").port();
    let (sender, came) = channel();
    std::thread::spawn(move || tracker.incoming().flatten().for_each(|stream| take(stream, &sender)));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let settings = format!("\n[observability]\nerrors = {{ endpoint = \"http://abc@127.0.0.1:{port}/42\" }}\n");
    let program = Toolchain::install(folder).program_set("uncaught", &folder.join("reports"), &settings);
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    client.send(
        b"GET /throws?token=hidden-query HTTP/1.1\r\nhost: a\r\ncookie: session=hidden-cookie\r\n\
          authorization: Bearer hidden-key\r\n\r\n",
    );
    let (head, body) = came.recv_timeout(PATIENCE).expect("a report");
    assert!(head.starts_with("POST /api/42/envelope/ HTTP/1.1\r\n"), "{head}");
    assert!(head.to_ascii_lowercase().contains("sentry_key=abc"), "{head}");
    for part in [
        r#""type":"TypeError","value":"thrown by the handler""#,
        r#""transaction":"GET /throws""#,
        r#""ip_address":"127.0.0.0""#,
        r#""filename":"src/main.ts""#,
    ] {
        assert!(body.contains(part), "no {part}: {body}");
    }
    assert!(!body.contains("hidden") && !head.contains("hidden"), "{head}{body}");
    assert_eq!(server.stop().code, Some(0));
}
