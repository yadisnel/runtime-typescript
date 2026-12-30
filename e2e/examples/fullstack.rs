//! `examples/fullstack` as somebody uses it who has no JavaScript, on four cores (065 FR-003), and its bill of materials
//! (013 SC-005).

#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use rt_e2e::client::{Answer, Client};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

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

/// The value of an attribute of an element.
fn attribute(element: &str, name: &str) -> String {
    let start = format!(" {name}=\"");
    element.split_once(&start).and_then(|(_, rest)| rest.split_once('"')).map_or("", |(value, _)| value).to_owned()
}

/// `text` as a name or a value of a form.
fn encoded(text: &str) -> String {
    let letter = |byte: u8| {
        if byte.is_ascii_alphanumeric() { char::from(byte).to_string() } else { format!("%{byte:02X}") }
    };
    text.bytes().map(letter).collect::<Vec<_>>().concat()
}

/// A browser without JavaScript: it keeps its cookies, sends forms and follows the answers.
struct Visitor {
    address: SocketAddr,
    language: &'static str,
    cookies: BTreeMap<String, String>,
    path: String,
    page: Answer,
}

impl Visitor {
    fn open(address: SocketAddr, language: &'static str, path: &str) -> Self {
        let page = Answer { status: 0, headers: Vec::new(), body: String::new() };
        let mut visitor = Self { address, language, cookies: BTreeMap::new(), path: String::new(), page };
        visitor.go(path);
        visitor
    }

    fn cookie(&self) -> String {
        let pairs: Vec<String> = self.cookies.iter().map(|(name, value)| format!("{name}={value}")).collect();
        pairs.join("; ")
    }

    /// Sends a request in a connection of its own, which any core may take.
    fn ask(&mut self, path: &str, form: Option<&str>) {
        let (language, cookie, from) = (self.language, self.cookie(), &self.path);
        let method = if form.is_some() { "POST" } else { "GET" };
        let body = form.unwrap_or_default();
        let of_form = form.map_or_else(String::new, |body| {
            let length = body.len();
            format!(
                "content-type: application/x-www-form-urlencoded\r\ncontent-length: {length}\r\n\
                 origin: http://localhost\r\nreferer: http://localhost{from}\r\n"
            )
        });
        let mut client = Client::connect(self.address);
        let head = format!(
            "{method} {path} HTTP/1.1\r\nhost: localhost\r\naccept: text/html\r\naccept-language: {language}\r\n\
             cookie: {cookie}\r\n{of_form}\r\n"
        );
        client.send(format!("{head}{body}").as_bytes());
        let answer = client.answer();
        for (_, value) in answer.headers.iter().filter(|(name, _)| name == "set-cookie") {
            let pair = value.split(';').next().unwrap_or_default();
            let (name, value) = pair.split_once('=').expect("a cookie");
            self.cookies.insert(name.to_owned(), value.to_owned());
        }
        path.clone_into(&mut self.path);
        self.page = answer;
    }

    fn go(&mut self, path: &str) {
        self.ask(path, None);
        self.follow();
    }

    fn follow(&mut self) {
        while let Some(next) = self.page.header("location").map(str::to_owned) {
            self.ask(next.strip_prefix("http://localhost").unwrap_or(&next), None);
        }
    }

    /// Sends the form at `at` of the content of the page with these fields and the hidden ones that it has.
    fn send(&mut self, at: usize, fields: &[(&str, &str)]) {
        let content = self.page.body.split_once("<main>").expect("the content").1;
        let form = content.split("<form").nth(at + 1).and_then(|form| form.split("</form>").next()).expect("a form");
        let inputs = form.split("<input").skip(1).filter_map(|input| input.split('>').next());
        let hidden = inputs.filter(|input| attribute(input, "type") == "hidden");
        let own = hidden.map(|input| (attribute(input, "name"), attribute(input, "value")));
        let written = fields.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
        let pair = |(name, value): (String, String)| encoded(&name) + "=" + &encoded(&value);
        let body = own.chain(written).map(pair).collect::<Vec<_>>().join("&");
        let action = attribute(form.split('>').next().unwrap_or_default(), "action");
        self.ask(&action, Some(&body));
        self.follow();
    }

    /// Opens the stream of the server function at `path`, when it is one.
    fn listen(&self, path: &str) -> Option<BufReader<TcpStream>> {
        let mut client = TcpStream::connect(self.address).expect("the server takes the connection");
        client.set_read_timeout(Some(PATIENCE)).expect("a limit for the wait");
        let (input, cookie) = (encoded("{\"after\":\"0\"}"), self.cookie());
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
    paths.find(|path| visitor.listen(path).is_some()).unwrap_or_else(|| panic!("no stream in {list}"))
}

// covers 065/FR-003, 013/FR-011, 013/SC-005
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
    let mut readers: Vec<_> = (0..READERS).map(|_| grace.listen(&path).expect("a stream")).collect();
    ada.go("/chat");
    for text in ["first", "second"] {
        ada.send(0, &[("body", text)]);
        for reader in &mut readers {
            wait_for(reader, &format!("\"body\":\"{text}\""));
        }
    }
}
