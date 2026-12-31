//! `examples/fullstack` as somebody uses it who has no JavaScript, on four cores, and its bill of materials.

#![cfg(target_os = "linux")]

use std::fs;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;
use rt_e2e::visitor::{Visitor, encoded};

mod bill;

const PATIENCE: Duration = Duration::from_secs(10);
/// So many readers that they are not all on one core.
const READERS: usize = 16;
/// The length of the name of a server function in its URL.
const NAME: usize = 13;

/// A mail server that takes each message and gives its lines.
fn mail_server() -> (u16, Receiver<Vec<String>>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
    let port = listener.local_addr().expect("the address of a listener").port();
    let (sender, mails) = channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let lines = session(BufReader::new(stream.expect("a client")));
            if sender.send(lines).is_err() {
                return;
            }
        }
    });
    (port, mails)
}

fn say(stream: &mut BufReader<TcpStream>, line: &str) {
    stream.get_mut().write_all(line.as_bytes()).expect("the client reads");
}

/// The lines of a client of SMTP, up to the end of its message.
fn session(mut stream: BufReader<TcpStream>) -> Vec<String> {
    say(&mut stream, "220 mail.example ESMTP\r\n");
    let mut lines = Vec::new();
    let mut is_message = false;
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).expect("a line") == 0 {
            return lines;
        }
        let line = line.trim_end().to_owned();
        match line.as_str() {
            "." => {
                say(&mut stream, "250 taken\r\n");
                return lines;
            }
            "DATA" => {
                is_message = true;
                say(&mut stream, "354 go on\r\n");
            }
            _ if !is_message => say(&mut stream, "250 mail.example\r\n"),
            _ => {}
        }
        lines.push(line);
    }
}

/// Opens the stream of the server function at `path`, when it is one.
fn listen(visitor: &Visitor, path: &str) -> Option<BufReader<TcpStream>> {
    let mut client = TcpStream::connect(visitor.address).expect("the server takes the connection");
    client.set_read_timeout(Some(PATIENCE)).expect("a limit for the wait");
    let (input, cookie) = (encoded("{\"after\":\"0\"}"), visitor.cookie());
    let head = format!(
        "GET {path}?i={input} HTTP/1.1\r\nhost: localhost\r\naccept: text/event-stream\r\ncookie: {cookie}\r\n\r\n"
    );
    client.write_all(head.as_bytes()).expect("the server reads");
    let mut stream = BufReader::new(client);
    let mut is_stream = false;
    loop {
        let mut line = String::new();
        stream.read_line(&mut line).expect("a header");
        is_stream |= line.to_ascii_lowercase().starts_with("content-type: text/event-stream");
        if line.trim_end().is_empty() {
            return is_stream.then_some(stream);
        }
    }
}

/// Reads until `text` comes.
fn wait_for(stream: &mut BufReader<TcpStream>, text: &str) {
    let mut seen = Vec::new();
    let mut byte = [0];
    while !seen.ends_with(text.as_bytes()) {
        stream.read_exact(&mut byte).unwrap_or_else(|error| {
            panic!("{text:?} does not come: {error}: {}", String::from_utf8_lossy(&seen));
        });
        seen.push(byte[0]);
    }
}

fn signed_up(address: SocketAddr, language: &'static str, name: &str) -> Visitor {
    let mut visitor = Visitor::open(address, language, "/sign-up");
    let email = format!("{name}@example.com");
    visitor.send(0, &[("name", name), ("email", &email), ("password", "correct horse battery")]);
    assert_eq!((visitor.page.status, visitor.path.as_str()), (200, "/tasks"), "{:?}", visitor.page);
    visitor
}

/// The path of the only stream of the application.
fn stream_of(visitor: &Visitor) -> String {
    let list = Client::connect(visitor.address).get("/_rt/fn").body;
    let names = list.split('"').filter(|name| name.len() == NAME);
    let mut paths = names.map(|name| format!("/_rt/fn/{name}"));
    paths.find(|path| listen(visitor, path).is_some()).unwrap_or_else(|| panic!("no stream in {list}"))
}

#[test]
fn people_use_the_application_without_javascript() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let copy = folder.join("fullstack");
    // A run before this one left its database there.
    let _ = fs::remove_dir_all(&copy);
    let program = Toolchain::install(folder).example("fullstack", &copy);
    bill::check(&program, &copy.join("fullstack"));
    let database = program.with_extension("db");
    let (port, mails) = mail_server();
    let port = port.to_string();
    let variables = [
        ("RT_CORES", "4"),
        ("RT_SECRET", "a secret that only this test has"),
        ("DATABASE", database.to_str().expect("a path")),
        ("SMTP_HOST", "127.0.0.1"),
        ("SMTP_PORT", &port),
    ];
    // The migrations are in the folder where the program runs.
    let mut command = Command::new(&program);
    let server = Server::run(command.current_dir(copy.join("fullstack")), &variables);

    let home = Visitor::open(server.address, "en", "/").page.body;
    assert!(home.contains("<link rel=\"stylesheet\"") && home.contains(" srcset=\""), "{home}");

    let mut ada = signed_up(server.address, "en", "ada");
    let mail = mails.recv_timeout(PATIENCE).expect("the mail of a new person");
    assert!(mail.iter().any(|line| line.contains("ada@example.com")), "{mail:?}");
    ada.send(0, &[("title", "Write <the> notes")]);
    assert!(ada.page.body.contains("Write &lt;the&gt; notes"), "{:?}", ada.page);

    let grace = signed_up(server.address, "es", "grace");
    assert!(grace.page.body.contains("<html lang=\"es\"") && !grace.page.body.contains("notes"), "{:?}", grace.page);

    let path = stream_of(&grace);
    let mut readers: Vec<_> = (0..READERS).map(|_| listen(&grace, &path).expect("a stream")).collect();
    ada.go("/chat");
    for text in ["first", "second"] {
        ada.send(0, &[("body", text)]);
        for reader in &mut readers {
            wait_for(reader, &format!("\"body\":\"{text}\""));
        }
    }
}
