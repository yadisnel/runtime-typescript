//! The sockets that a program starts, against a server of this program and without the engine.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::thread::JoinHandle;
use std::time::Duration;

use rt_std_http::client::socket::{End, Message, Socket, Target};
use rt_std_http::ws::{Conn, Event, MAX_MESSAGE, Settings, Side, handshake};
use rt_std_net::NetError;
use rt_std_net::link::Limit;

/// The longest wait of a server for what its client writes.
const LONG: Duration = Duration::from_secs(20);

/// Runs a future that never waits.
fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(ended) => ended,
        Poll::Pending => panic!("nothing waits without the engine"),
    }
}

/// A server for one connection, which does with it what `serve` says.
fn server(serve: impl FnOnce(TcpStream) + Send + 'static) -> (u16, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let thread = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a connection");
        stream.set_read_timeout(Some(LONG)).expect("an open connection");
        serve(stream);
    });
    (port, thread)
}

fn read_head(stream: &mut TcpStream) -> String {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte).expect("the client writes");
        head.extend(byte);
    }
    String::from_utf8(head).expect("a text")
}

/// Agrees on a WebSocket, sends `first` with the answer, and gives back every message until the end. `two` gets two
/// messages at once, and `end` the end.
fn echo(mut stream: TcpStream, first: &str) {
    let head = read_head(&mut stream);
    assert!(head.starts_with("GET /chat?x=1 HTTP/1.1\r\n") && head.contains("X-One: 1\r\n"), "{head}");
    let field = |line: &str| line.split_once(": ").map(|(name, value)| (name.to_owned(), value.to_owned()));
    let fields: Vec<(String, String)> = head.lines().filter_map(field).collect();
    let (fields, agreed) = handshake::accept("GET", &fields, &["b".to_owned()], true).expect("a request");
    let mut answer = "HTTP/1.1 101 Switching Protocols\r\n".to_owned();
    answer.extend(fields.iter().map(|(name, value)| format!("{name}: {value}\r\n")));
    let settings = Settings { side: Side::Server, compress: agreed.compress, max_message: MAX_MESSAGE };
    let mut conn = Conn::new(settings);
    conn.send_text(first).expect("an open connection");
    stream.write_all(&[answer.as_bytes(), b"\r\n", &conn.take_output()].concat()).expect("the client reads");
    let mut block = [0; 4096];
    while !conn.is_closed() {
        let count = stream.read(&mut block).expect("the client writes");
        assert!(count > 0, "the client left without an end");
        for event in conn.feed(&block[..count]) {
            match event {
                Event::Text(text) if text == "end" => conn.close(Some(4000), "bye").expect("an end"),
                Event::Text(text) if text == "two" => {
                    for text in ["first", "last"] {
                        conn.send_text(text).expect("an open connection");
                    }
                }
                Event::Text(text) => conn.send_text(&text).expect("an open connection"),
                Event::Binary(data) => conn.send_binary(&data).expect("an open connection"),
                Event::Close { code, reason } => conn.close(Some(code), &reason).expect("an end"),
                Event::Ping(_) | Event::Pong(_) => {}
            }
        }
        stream.write_all(&conn.take_output()).expect("the client reads");
    }
}

fn connect(port: u16) -> Result<Socket, NetError> {
    let target = Target {
        host: "127.0.0.1".to_owned(),
        port,
        path: "/chat?x=1".to_owned(),
        headers: vec![("X-One".to_owned(), "1".to_owned())],
        protocols: vec!["a".to_owned(), "b".to_owned()],
        compress: true,
        ..Target::default()
    };
    run(Socket::connect(&target, MAX_MESSAGE, Limit::after(None)))
}

fn text(text: &str) -> Message {
    Message::Text(text.to_owned())
}

#[test]
fn messages_go_and_come_until_this_side_ends() {
    let (port, thread) = server(|stream| echo(stream, "hello"));
    let socket = connect(port).expect("a WebSocket");
    assert_eq!((socket.agreed().protocol.as_deref(), socket.agreed().compress), (Some("b"), Some(15)));
    assert_eq!(run(socket.next()), Ok(text("hello")), "it came with the answer");
    for message in [text("héllo"), text(&"long ".repeat(50_000)), Message::Binary(vec![0, 255, 7])] {
        run(socket.send(&message)).expect("an open connection");
        assert_eq!(run(socket.next()), Ok(message));
    }
    assert_eq!(socket.buffered(), 0);
    run(socket.send(&text("two"))).expect("an open connection");
    assert_eq!(run(socket.next()), Ok(text("first")));
    assert_eq!(run(socket.close(Some(9), "")).expect_err("a wrong code").code, "ERR_WS_ARGUMENT");
    assert_eq!(run(socket.close(Some(1001), "")).expect_err("a code of the protocol").code, "ERR_WS_ARGUMENT");
    // The server answers with the code and without words.
    let end = End { code: 1000, reason: String::new() };
    assert_eq!(run(socket.close(Some(1000), "done")).as_ref(), Ok(&end));
    assert_eq!(run(socket.send(&text("late"))).expect_err("a closed WebSocket").code, "ERR_WS_CLOSED");
    assert_eq!(run(socket.next()), Ok(text("last")), "it came before the end");
    assert_eq!(run(socket.next()), Err(end));
    thread.join().expect("a server that ends well");
}

#[test]
fn the_other_side_ends_with_its_code_or_without_a_word() {
    let (port, thread) = server(|stream| echo(stream, ""));
    let socket = connect(port).expect("a WebSocket");
    assert_eq!(run(socket.next()), Ok(text("")));
    run(socket.send(&text("end"))).expect("an open connection");
    assert_eq!(run(socket.next()), Err(End { code: 4000, reason: "bye".to_owned() }));
    thread.join().expect("a server that ends well");
}

#[test]
fn the_program_may_say_the_host() {
    let (port, thread) = server(|mut stream| {
        let head = read_head(&mut stream);
        let hosts: Vec<&str> = head.lines().filter(|line| line.to_ascii_lowercase().starts_with("host:")).collect();
        assert_eq!(hosts, ["Host: other.test"]);
    });
    let target = Target {
        host: "127.0.0.1".to_owned(),
        port,
        path: "/".to_owned(),
        headers: vec![("host".to_owned(), "other.test".to_owned())],
        ..Target::default()
    };
    // The server leaves without an answer.
    assert!(run(Socket::connect(&target, MAX_MESSAGE, Limit::after(None))).is_err());
    thread.join().expect("one host");
}

#[test]
fn a_server_that_starts_no_websocket_is_an_error() {
    for answer in ["HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nno", "HTTP/1.1 101 Go\r\n\r\n", "what\r\n\r\n", ""] {
        let (port, thread) = server(move |mut stream| {
            read_head(&mut stream);
            stream.write_all(answer.as_bytes()).expect("the client reads");
        });
        assert_eq!(connect(port).expect_err("no WebSocket").code, "ERR_WS_HANDSHAKE", "{answer:?}");
        thread.join().expect("a server that ends well");
    }
}
