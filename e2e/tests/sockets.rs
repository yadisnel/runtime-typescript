//! What a program sends through a `WebSocket` and as events, also when its process ends.

#![cfg(target_os = "linux")]

use std::collections::VecDeque;
use std::io::{ErrorKind, Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;
use rt_std_http::ws::handshake::Request;
use rt_std_http::ws::{Conn, Event, MAX_MESSAGE, Settings, Side};

const PATIENCE: Duration = Duration::from_secs(10);
/// Enough for the server to do what was sent, and for a message that should not come.
const MOMENT: Duration = Duration::from_millis(300);

fn program() -> &'static Path {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
        Toolchain::install(folder).program("sockets", &folder.join("sockets"))
    })
}

fn started(cores: &str) -> Server {
    Server::start(program(), &[("RT_CORES", cores)])
}

/// A WebSocket with the server.
struct Socket {
    stream: TcpStream,
    conn: Conn,
    events: VecDeque<Event>,
}

/// Reads the head of an answer, byte by byte, so that nothing after it is lost.
fn head(stream: &mut TcpStream) -> String {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte).expect("the head of an answer");
        head.push(byte[0]);
    }
    String::from_utf8(head).expect("a text")
}

impl Socket {
    fn connect(address: SocketAddr, path: &str, protocols: &[&str], compress: bool) -> Self {
        let mut stream = TcpStream::connect(address).expect("the server takes the connection");
        stream.set_read_timeout(Some(PATIENCE)).expect("a limit for the wait");
        let protocols = protocols.iter().map(ToString::to_string).collect();
        let request = Request::new([7; 16], protocols, compress);
        let fields: Vec<String> = request.fields().iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
        let fields = fields.concat();
        write!(stream, "GET {path} HTTP/1.1\r\nHost: localhost\r\n{fields}\r\n").expect("the server reads");
        let head = head(&mut stream);
        let mut lines = head.lines();
        assert_eq!(lines.next(), Some("HTTP/1.1 101 Switching Protocols"), "{head}");
        let named = |line: &str| line.split_once(": ").map(|(name, value)| (name.to_owned(), value.to_owned()));
        let agreed = request.check(101, &lines.filter_map(named).collect::<Vec<_>>()).expect("the server agrees");
        let side = Side::Client(|| [1, 2, 3, 4]);
        let conn = Conn::new(Settings { side, compress: agreed.compress, max_message: MAX_MESSAGE });
        Self { stream, conn, events: VecDeque::new() }
    }

    fn flush(&mut self) {
        let output = self.conn.take_output();
        self.stream.write_all(&output).expect("the server reads");
    }

    fn send(&mut self, text: &str) {
        self.conn.send_text(text).expect("it is open");
        self.flush();
    }

    /// The next message or the end; nothing when none comes in `wait`.
    fn next_in(&mut self, wait: Duration) -> Option<Event> {
        self.stream.set_read_timeout(Some(wait)).expect("a limit for the wait");
        let mut buffer = vec![0; 64 << 10];
        loop {
            while let Some(event) = self.events.pop_front() {
                if !matches!(event, Event::Ping(_) | Event::Pong(_)) {
                    return Some(event);
                }
            }
            match self.stream.read(&mut buffer) {
                Ok(0) => self.events.extend(self.conn.finish()),
                Ok(read) => self.events.extend(self.conn.feed(&buffer[..read])),
                Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return None,
                Err(error) => panic!("{error}"),
            }
        }
    }

    fn next(&mut self) -> Event {
        self.next_in(PATIENCE).expect("something comes")
    }

    fn text(&mut self) -> String {
        match self.next() {
            Event::Text(text) => text,
            other => panic!("no text: {other:?}"),
        }
    }

    /// The code and the reason of the end, which the client answers.
    fn end(&mut self) -> (u16, String) {
        let Event::Close { code, reason } = self.next() else { panic!("the WebSocket goes on") };
        self.flush();
        (code, reason)
    }
}

#[test]
fn a_program_answers_the_messages_of_a_web_socket() {
    let server = started("1");
    let mut socket = Socket::connect(server.address, "/echo", &["c", "b"], true);
    assert_eq!(socket.text(), "hello b");
    let long = "é".repeat(400);
    for text in ["slow", "fast", &long, ""] {
        socket.send(text);
    }
    for text in ["slow", "fast", &long, ""] {
        assert_eq!(socket.text(), text);
    }
    socket.conn.send_binary(&[0, 255]).expect("it is open");
    socket.conn.ping(b"here").expect("it is open");
    socket.flush();
    assert_eq!(socket.next(), Event::Binary(vec![0, 255]));
    socket.send("leave");
    assert_eq!(socket.end(), (3001, "after 6".to_owned()));

    let mut failing = Socket::connect(server.address, "/echo", &["a"], false);
    assert_eq!(failing.text(), "hello a");
    failing.send("fail");
    failing.send("nobody reads it");
    assert_eq!(failing.end(), (1011, String::new()));

    let mut large = Socket::connect(server.address, "/echo", &[], false);
    assert_eq!(large.text(), "hello ");
    large.send(&"x".repeat(1001));
    assert_eq!(large.end(), (1009, "a message over the limit".to_owned()));

    let gone = Socket::connect(server.address, "/echo", &["a"], false);
    drop(gone);
    thread::sleep(MOMENT);
    assert_eq!(Client::connect(server.address).get("/echo").status, 426);
    let errors = server.stop().errors;
    for line in ["closed b 3001", "Error: the handler failed", "closed a 1011", "closed  1009", "closed a 1006"] {
        assert!(errors.contains(line), "{line}: {errors}");
    }
}

#[test]
fn a_loop_reads_the_messages_until_the_end() {
    let server = started("1");
    let mut socket = Socket::connect(server.address, "/loop", &[], false);
    for text in ["one", "two", "three"] {
        socket.send(text);
    }
    assert_eq!([socket.text(), socket.text(), socket.text()], ["ONE", "TWO", "THREE"]);
    socket.conn.close(Some(1000), "").expect("a right end");
    socket.flush();
    assert_eq!(socket.end().0, 1000);
    let errors = server.stop().errors;
    assert!(errors.contains("the loop ended"), "{errors}");
}

#[test]
fn a_client_that_reads_nothing_does_not_fill_the_memory() {
    let server = started("1");
    let mut socket = Socket::connect(server.address, "/flood", &[], false);
    socket.send("go");
    thread::sleep(MOMENT * 3);
    // The server has ended it, and the end comes after what waited: far less than the 200 MB of the program.
    let mut bytes = 0;
    let code = loop {
        match socket.next() {
            Event::Text(text) => bytes += text.len(),
            Event::Close { code, .. } => break code,
            other => panic!("{other:?}"),
        }
    };
    socket.flush();
    assert_eq!(code, 1009);
    assert!(bytes < 32 << 20, "{bytes}");
    let errors = server.stop().errors;
    assert!(errors.contains("flooded true") && errors.contains("flood 1009"), "{errors}");
}

/// A frame of a client with a mask of zeros, which leaves the bytes as they are.
fn frame(first: u8, payload: &[u8]) -> Vec<u8> {
    let length = u8::try_from(payload.len()).expect("a short frame");
    [&[first, 0x80 | length, 0, 0, 0, 0], payload].concat()
}

#[test]
fn a_message_in_several_frames_and_pieces_comes_whole() {
    let server = started("1");
    let mut socket = Socket::connect(server.address, "/echo", &[], false);
    assert_eq!(socket.text(), "hello ");
    socket.stream.set_nodelay(true).expect("a connection");
    // The first cut is inside a character, and a ping goes between two frames.
    let (start, end) = "héllo".as_bytes().split_at(2);
    let frames = [frame(0x01, start), frame(0x89, b"here"), frame(0x00, end), frame(0x80, b"")].concat();
    for piece in frames.chunks(3) {
        socket.stream.write_all(piece).expect("the server reads");
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(socket.text(), "héllo");
    socket.stream.write_all(&frame(0x80, b"nothing goes on")).expect("the server reads");
    assert_eq!(socket.end().0, 1002);
}

#[test]
fn a_program_that_is_slow_makes_the_client_wait() {
    /// 64 MiB, far more than what the system keeps for a connection.
    const MESSAGES: usize = 1024;
    const MESSAGE: usize = 64 << 10;
    let server = started("1");
    let mut socket = Socket::connect(server.address, "/slow", &[], false);
    let message = vec![0; MESSAGE];
    for _ in 0..MESSAGES {
        socket.conn.send_binary(&message).expect("it is open");
    }
    socket.conn.send_text("count").expect("it is open");
    let output = socket.conn.take_output();
    socket.stream.set_write_timeout(Some(MOMENT * 3)).expect("a limit for the wait");
    let mut written = 0;
    let stopped = loop {
        match socket.stream.write(&output[written..]) {
            Ok(count) => written += count,
            Err(error) => break error,
        }
        assert!(written < output.len(), "the server takes all that nobody handles");
    };
    assert!(matches!(stopped.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut), "{stopped}");
    assert!(written < output.len() / 2, "{written}");
    assert_eq!(Client::connect(server.address).get("/open").body, "open");
    socket.stream.set_write_timeout(Some(PATIENCE)).expect("a limit for the wait");
    socket.stream.write_all(&output[written..]).expect("the server reads");
    assert_eq!(socket.text(), MESSAGES.to_string());
}

#[test]
fn a_topic_reaches_the_web_sockets_of_every_core() {
    let server = started("4");
    let mut sockets: Vec<Socket> = (0..40).map(|_| Socket::connect(server.address, "/chat", &[], false)).collect();
    for socket in &mut sockets {
        assert_eq!(socket.text(), "joined");
    }
    sockets[0].send("leave the topic");
    assert_eq!(sockets[0].text(), "left");
    sockets[0].send("first");
    for socket in &mut sockets[1..] {
        assert_eq!(socket.text(), "first");
    }
    sockets[1].send("second");
    for socket in &mut sockets[1..] {
        assert_eq!(socket.text(), "second", "each message comes once");
    }
    assert_eq!(sockets[0].next_in(MOMENT), None, "it has left the topic");
}

#[test]
fn a_server_that_ends_says_so_to_its_web_sockets_and_streams() {
    let server = started("2");
    let mut socket = Socket::connect(server.address, "/echo", &["a"], false);
    assert_eq!(socket.text(), "hello a");
    let mut events = TcpStream::connect(server.address).expect("the server takes the connection");
    events.set_read_timeout(Some(PATIENCE)).expect("a limit for the wait");
    events.write_all(b"GET /events HTTP/1.1\r\nHost: localhost\r\n\r\n").expect("the server reads");
    let head = head(&mut events);
    assert!(head.contains("200 OK") && head.to_ascii_lowercase().contains("text/event-stream"), "{head}");
    thread::sleep(MOMENT);
    let begin = Instant::now();
    server.signal("TERM");
    assert_eq!(socket.end(), (1001, "the server is ending".to_owned()));
    let mut body = String::new();
    events.read_to_string(&mut body).expect("the stream ends");
    assert!(body.contains("retry: 10\n") && body.contains("data: 1\n"), "{body}");
    assert!(body.contains("event: shutdown\n"), "{body}");
    let ended = server.ended();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
    assert!(ended.errors.contains("closed a 1001"), "{}", ended.errors);
    assert!(begin.elapsed() < PATIENCE / 2, "nothing waits for the time of the end");
}
