//! The clients of WebSocket and of events of a program, against servers that cut their messages, that do not read, that leave
//! without a word and that come back, and against a server of rt.

#![cfg(target_os = "linux")]

use std::io::{BufRead as _, BufReader, ErrorKind, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use rt_e2e::peer::{Asked, Peer, command, printed};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;
use rt_std_http::ws::{Conn, Event, MAX_MESSAGE, Settings, Side, handshake};

const PATIENCE: Duration = Duration::from_secs(10);
/// How long a write waits until it counts as stopped.
const STOPPED: Duration = Duration::from_millis(500);
/// The time between two pieces of a frame, so that each one comes apart.
const PAUSE: Duration = Duration::from_millis(5);
/// What `sockets.ts` sends and expects: 64 MiB, far more than what the system keeps for a connection.
const MESSAGES: usize = 1024;
const MESSAGE: usize = 64 << 10;
const HERE: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 0);

/// The programs of the two sides.
struct Programs {
    clients: PathBuf,
    sockets: PathBuf,
}

fn programs() -> &'static Programs {
    static PROGRAMS: OnceLock<Programs> = OnceLock::new();
    PROGRAMS.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let (toolchain, folder) = (Toolchain::install(folder), folder.join("talks"));
        Programs { clients: toolchain.program("clients", &folder), sockets: toolchain.program("sockets", &folder) }
    })
}

fn own() -> Server {
    Server::start(&programs().sockets, &[("RT_CORES", "1")])
}

/// The side of a server of the test.
struct Socket {
    stream: TcpStream,
    conn: Conn,
}

impl Socket {
    /// Accepts the WebSocket that a request asks for, without compression.
    fn accept(asked: Asked) -> Self {
        let Asked { mut stream, fields, .. } = asked;
        let (fields, _) = handshake::accept("GET", &fields, &[], false).expect("the request of a WebSocket");
        let fields: Vec<String> = fields.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
        write!(stream, "HTTP/1.1 101 Switching Protocols\r\n{}\r\n", fields.concat()).expect("the client reads");
        stream.set_nodelay(true).expect("a connection");
        let conn = Conn::new(Settings { side: Side::Server, compress: false, max_message: MAX_MESSAGE });
        Self { stream, conn }
    }

    fn flush(&mut self) {
        let output = self.conn.take_output();
        self.stream.write_all(&output).expect("the client reads");
    }

    /// Reads up to the end of the client, and gives what came with the end as the last event.
    fn rest(&mut self) -> Vec<Event> {
        let (mut events, mut block) = (Vec::new(), vec![0; MESSAGE]);
        while !matches!(events.last(), Some(Event::Close { .. })) {
            let read = self.stream.read(&mut block).expect("the client goes on or ends");
            events.extend(if read == 0 { Vec::from_iter(self.conn.finish()) } else { self.conn.feed(&block[..read]) });
        }
        // The client may close once both sides have said that they end.
        let _ = self.stream.write_all(&self.conn.take_output());
        events
    }

    fn close(&mut self, code: u16, reason: &str) {
        self.conn.close(Some(code), reason).expect("a right end");
        self.flush();
    }
}

/// A frame of a server.
fn frame(first: u8, payload: &[u8]) -> Vec<u8> {
    let length = match u8::try_from(payload.len()) {
        Ok(length) if length < 126 => vec![length],
        _ => [&[126][..], &u16::try_from(payload.len()).expect("a length of two bytes").to_be_bytes()].concat(),
    };
    [&[first], length.as_slice(), payload].concat()
}

/// Messages in several frames: a text whose first cut is inside a character, with a ping in the middle, some bytes, a text
/// of nothing and one of 200,000 bytes.
fn cut(asked: Asked) {
    let mut socket = Socket::accept(asked);
    let (start, end) = "héllo".as_bytes().split_at(2);
    let (middle, end) = end.split_at(1);
    let text = [frame(0x01, start), frame(0x89, b"here"), frame(0x00, middle), frame(0x80, end)].concat();
    let bytes = [frame(0x02, &[1]), frame(0x00, &[2]), frame(0x80, &[3]), frame(0x81, b"")].concat();
    for piece in text.chunks(3).chain(bytes.chunks(1)) {
        socket.stream.write_all(piece).expect("the client reads");
        thread::sleep(PAUSE);
    }
    let part = [b'x'; 1000];
    let first = std::iter::once(frame(0x01, &part));
    let large = first.chain((1..199).map(|_| frame(0x00, &part))).chain([frame(0x80, &part)]);
    socket.stream.write_all(&large.collect::<Vec<_>>().concat()).expect("the client reads");
    socket.close(3005, "enough");
    let events = socket.rest();
    assert_eq!(events.first(), Some(&Event::Pong(b"here".to_vec())), "the client answers the ping");
}

#[test]
fn a_message_that_comes_in_frames_and_pieces_is_one() {
    let server = Peer::start(HERE, cut);
    let given = printed(&programs().clients, &[("PART", "parts"), ("SERVER", &format!("ws://{}", server.address))]);
    let messages = "text héllo\nbytes 010203\ntext \ntext of 200000\n";
    assert_eq!(given, format!("{messages}the end\n{messages}close 3005 [enough] true\n"));
}

#[test]
fn each_side_knows_how_the_other_one_ends() {
    let (says, ends) = channel();
    let server = Peer::start(HERE, move |asked| {
        let is_gone = asked.path() == "/gone";
        let mut socket = Socket::accept(asked);
        if is_gone {
            socket.conn.send_text("one").expect("it is open");
            return socket.flush();
        }
        says.send(socket.rest()).expect("the test goes on");
    });
    let own = own();
    let given = printed(
        &programs().clients,
        &[
            ("PART", "endings"),
            ("SERVER", &format!("ws://{}", server.address)),
            ("OWN", &format!("ws://{}", own.address)),
        ],
    );
    let expected = "text one
ECONNRESET
text one
error
close 1006 [] false
the end
close 4999 [] true
text hello b
text of 400
bytes 00ff
the end
text hello a
close 3001 [after 1] true
text hello\u{20}
close 1009 [a message over the limit] true
";
    assert_eq!(given, expected);
    for (code, reason) in [(3001, "bye"), (4999, "later")] {
        let events = ends.recv_timeout(PATIENCE).expect("an end");
        assert_eq!(events, [Event::Close { code, reason: reason.to_owned() }]);
    }
    let errors = own.stop().errors;
    for line in ["closed b 3001", "closed a 3001", "closed  1009"] {
        assert!(errors.contains(line), "{line}: {errors}");
    }
}

/// Writes until the other side has read nothing for a while, says how much it was, and then writes the rest.
fn flood(asked: Asked, stopped: &Sender<usize>) {
    let mut socket = Socket::accept(asked);
    let message = vec![0; MESSAGE];
    for _ in 0..MESSAGES {
        socket.conn.send_binary(&message).expect("it is open");
    }
    socket.conn.close(Some(1000), "").expect("a right end");
    let output = socket.conn.take_output();
    socket.stream.set_write_timeout(Some(STOPPED)).expect("a limit for the wait");
    let mut written = 0;
    while written < output.len() {
        match socket.stream.write(&output[written..]) {
            Ok(count) => written += count,
            Err(error) => {
                assert!(matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut), "{error}");
                break;
            }
        }
    }
    stopped.send(written).expect("the test goes on");
    socket.stream.set_write_timeout(Some(PATIENCE)).expect("a limit for the wait");
    socket.stream.write_all(&output[written..]).expect("the client reads in the end");
    socket.rest();
}

/// Reads nothing until `listens` says so, and then says how many messages of the right size came.
fn deaf(asked: Asked, listens: &Mutex<Receiver<()>>, counted: &Sender<usize>) {
    let mut socket = Socket::accept(asked);
    listens.lock().expect("no thread failed").recv_timeout(PATIENCE).expect("the program asks for it");
    let events = socket.rest();
    let is_whole = |event: &&Event| matches!(event, Event::Binary(data) if data.len() == MESSAGE);
    counted.send(events.iter().filter(is_whole).count()).expect("the test goes on");
}

#[test]
fn a_side_that_does_not_read_makes_the_other_one_wait() {
    let ((stops, stopped), (listen, listens), (counts, counted)) = (channel(), channel(), channel());
    let (stopped, listens) = (Mutex::new(stopped), Mutex::new(listens));
    let server = Peer::start(HERE, move |asked| match asked.path() {
        "/flood" => flood(asked, &stops),
        "/deaf" => deaf(asked, &listens, &counts),
        "/stuck" => {
            let written = stopped.lock().expect("no thread failed").recv_timeout(PATIENCE).expect("the other thread");
            asked.reply("200 OK", "", &format!("stopped {}", written < MESSAGES * MESSAGE / 2));
        }
        _ => {
            listen.send(()).expect("the other thread waits");
            asked.reply("200 OK", "", "");
        }
    });
    let own = own();
    let given = printed(
        &programs().clients,
        &[
            ("PART", "waits"),
            ("SERVER", &format!("ws://{}", server.address)),
            ("OWN", &format!("ws://{}", own.address)),
        ],
    );
    let expected = "stopped true\nread true true\ntaken all false, some true\nsent true\nlate true true\n";
    assert_eq!(given, expected);
    assert_eq!(counted.recv_timeout(PATIENCE), Ok(MESSAGES), "each message comes once");
}

#[test]
fn a_source_of_events_goes_on_where_it_was_when_its_server_comes_back() {
    let first = own();
    let address = first.address;
    let mut client = command(&programs().clients, &[("PART", "events"), ("SERVER", &format!("http://{address}"))]);
    let mut client = client.stdout(Stdio::piped()).spawn().expect("the client runs");
    let mut lines = BufReader::new(client.stdout.take().expect("what it prints")).lines();
    let mut next = || lines.next().map(|line| line.expect("a line"));
    assert_eq!([next(), next()].map(Option::unwrap_or_default), ["event 1 [1]", "event 2 [2]"]);
    // The connection is open and has nothing more to say; the client asks in vain until the other server listens.
    assert_eq!(first.stop().code, Some(0));
    thread::sleep(PAUSE * 20);
    let second = Server::run_on(&mut Command::new(&programs().sockets), &[("RT_CORES", "1")], address);
    let rest: Vec<String> = std::iter::from_fn(next).collect();
    let expected = [
        "event 3 [3]",
        "event 4 [4]",
        "from the start: 2 [1]",
        "from the start: 3 [2]",
        "from 2: 4 [3]",
        "from 2: 5 [4]",
    ];
    assert_eq!(rest, expected);
    assert!(client.wait().expect("the end of the client").success());
    assert_eq!(second.stop().code, Some(0));
}
