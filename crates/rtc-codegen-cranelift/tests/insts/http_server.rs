//! The server of the programs whose first line is `// @http`, which write its place as `127.0.0.1:8080`. The path of a
//! request says what the server answers, and any other one gives the request back.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Condvar, Mutex};

use rt_std_http::ws::{Conn, Event, MAX_MESSAGE, Settings, Side, handshake};

/// How the programs write the place of the server.
const WRITTEN: &str = "127.0.0.1:8080";

/// How many requests came to `/busy`, whose first two find the server busy.
static BUSY: AtomicU32 = AtomicU32::new(0);

/// How many times a program asked for `/go`, and who waits for the next one.
static GONE: Mutex<u32> = Mutex::new(0);
static GOES: Condvar = Condvar::new();

struct Request {
    line: String,
    /// The fields but the host of this server, whose port changes.
    fields: Vec<String>,
    body: String,
}

/// The next chunk of a body, empty at its end; nothing when the client left.
fn chunk(from: &mut BufReader<TcpStream>) -> Option<Vec<u8>> {
    let mut size = String::new();
    from.read_line(&mut size).ok()?;
    let mut data = vec![0; usize::from_str_radix(size.trim_end(), 16).ok()? + 2];
    from.read_exact(&mut data).ok()?;
    data.truncate(data.len() - 2);
    Some(data)
}

/// The next request of a connection with a body that may still come; nothing at its end.
fn head(from: &mut BufReader<TcpStream>) -> Option<Request> {
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        if from.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        lines.push(match line.split_once(": ") {
            Some((name, value)) => format!("{}: {value}", name.to_ascii_lowercase()),
            None => line.trim_end_matches(" HTTP/1.1").to_owned(),
        });
    }
    let line = lines.remove(0);
    lines.retain(|line| !["host: 127.0.0.1:", "host: localhost:"].iter().any(|own| line.starts_with(own)));
    Some(Request { line, fields: lines, body: String::new() })
}

/// The same request with all of its body.
fn whole(request: Request, from: &mut BufReader<TcpStream>) -> Option<Request> {
    let length = request.fields.iter().find_map(|line| line.strip_prefix("content-length: "));
    let mut body = vec![0; length.map_or(0, |length| length.parse().expect("a length"))];
    from.read_exact(&mut body).ok()?;
    if request.fields.iter().any(|field| field == "transfer-encoding: chunked") {
        loop {
            let data = chunk(from)?;
            if data.is_empty() {
                break;
            }
            body.extend(data);
        }
    }
    Some(Request { body: String::from_utf8(body).expect("a text"), ..request })
}

/// Gives each chunk of the body back when it comes.
fn echo_chunks(from: &mut BufReader<TcpStream>) -> Option<()> {
    from.get_mut().write_all(b"HTTP/1.1 200 Said\r\nTransfer-Encoding: chunked\r\n\r\n").ok()?;
    loop {
        let data = chunk(from)?;
        let answer = [format!("{:x}\r\n", data.len()).as_bytes(), &data, b"\r\n"].concat();
        from.get_mut().write_all(&answer).ok()?;
        if data.is_empty() {
            return Some(());
        }
    }
}

/// Says how many bytes the body has.
fn count(from: &mut BufReader<TcpStream>) -> Option<()> {
    let mut length = 0;
    loop {
        let data = chunk(from)?;
        if data.is_empty() {
            break;
        }
        length += data.len();
    }
    let length = length.to_string();
    let answer = format!("HTTP/1.1 200 Said\r\nContent-Length: {}\r\n\r\n{length}", length.len());
    from.get_mut().write_all(answer.as_bytes()).ok()
}

/// A stream of events that ends, for a client that connects again: the first one, the one after the event `1`, whose id
/// comes without an event, and an answer that ends the source.
fn events(request: &Request) -> (String, String, String) {
    let last = request.fields.iter().find_map(|field| field.strip_prefix("last-event-id: "));
    let body = match last {
        None => "retry: 1\ndata: a\ndata: b\n\nid: 1\nevent: other\ndata: c\n\ndata: not whole",
        Some("1") => ": nothing\ndata: d\n\nid: 2\n\n",
        Some(_) => return ("204".to_owned(), String::new(), String::new()),
    };
    ("200".to_owned(), "Content-Type: text/event-stream; charset=utf-8\r\n".to_owned(), body.to_owned())
}

/// What a request says, which the answer gives back.
fn said(request: &Request) -> String {
    format!("{} [{}] {}", request.line, request.fields.join(", "), request.body)
}

/// The bytes after what `/refuses` says to a request with `LONG`: more than what comes with the head of an answer.
const PADDING: usize = 256 << 10;
const LONG: &str = "long";
/// The chunks, of as many bytes, of the body of `/flood`.
const FLOOD: usize = 16;

/// The status, the fields and the body of the answer to a request.
fn answer(request: &Request) -> (String, String, String) {
    let (_, target) = request.line.split_once(' ').expect("a target");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let parts: Vec<&str> = path.split('/').skip(1).collect();
    match parts[..] {
        ["status", status] => (status.to_owned(), String::new(), format!("status {status}")),
        ["to", status] => (status.to_owned(), format!("Location: {query}\r\n"), String::new()),
        ["busy"] if BUSY.fetch_add(1, Ordering::Relaxed) < 2 => {
            ("503".to_owned(), "Retry-After: 0\r\n".to_owned(), "busy".to_owned())
        }
        ["cookies"] => ("200".to_owned(), "Set-Cookie: a=1\r\nSet-Cookie: b=2; Path=/x\r\n".to_owned(), String::new()),
        ["events"] => events(request),
        ["points"] => {
            let body = "data: {\"x\":1}\n\nid:\ndata: {\"x\":\ndata: 2}\n\n".to_owned();
            ("200".to_owned(), "Content-Type: text/event-stream\r\n".to_owned(), body)
        }
        ["json"] => ("200".to_owned(), "Content-Type: application/json\r\n".to_owned(), "{\"a\":[1,2]}".to_owned()),
        ["go"] => {
            *GONE.lock().expect("the count") += 1;
            GOES.notify_all();
            ("204".to_owned(), String::new(), String::new())
        }
        ["refuses"] => {
            let padding = if request.body.contains(LONG) { PADDING } else { 0 };
            ("400".to_owned(), String::new(), said(request) + &" ".repeat(padding))
        }
        _ => ("200".to_owned(), String::new(), said(request)),
    }
}

/// Speaks WebSocket and gives back each message, with another one after `two`. It ends after `end`, and leaves without a
/// word after `leave`.
fn echo(stream: &mut BufReader<TcpStream>, request: &Request) -> Option<()> {
    let named = |field: &String| field.split_once(": ").map(|(name, value)| (name.to_owned(), value.to_owned()));
    let fields: Vec<(String, String)> = request.fields.iter().filter_map(named).collect();
    let (fields, agreed) = handshake::accept("GET", &fields, &["chat".to_owned()], true).ok()?;
    let fields: Vec<String> = fields.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
    let answer = format!("HTTP/1.1 101 Said\r\n{}\r\n", fields.concat());
    stream.get_mut().write_all(answer.as_bytes()).ok()?;
    let settings = Settings { side: Side::Server, compress: agreed.compress, max_message: MAX_MESSAGE };
    let mut conn = Conn::new(settings);
    while !conn.is_closed() {
        let data = stream.fill_buf().ok()?.to_vec();
        stream.consume(data.len());
        for event in conn.feed(&data) {
            match event {
                Event::Text(text) if text == "leave" => return None,
                Event::Text(text) => {
                    conn.send_text(&text).ok()?;
                    if text == "two" {
                        conn.send_text("last").ok()?;
                    }
                    if text == "end" {
                        conn.close(Some(1000), "").ok()?;
                    }
                }
                Event::Binary(data) => conn.send_binary(&data).ok()?,
                Event::Close { .. } => conn.close(None, "").ok()?,
                Event::Ping(_) | Event::Pong(_) => {}
            }
        }
        stream.get_mut().write_all(&conn.take_output()).ok()?;
    }
    Some(())
}

/// Gives a body in two parts, the second one after a request to `/go`, which a client sends when it has the first one.
fn in_parts(stream: &mut TcpStream) -> std::io::Result<()> {
    let before = *GONE.lock().expect("the count");
    stream.write_all(b"HTTP/1.1 200 Said\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nfirst\r\n")?;
    let gone = GONE.lock().expect("the count");
    drop(GOES.wait_while(gone, |gone| *gone == before).expect("the count"));
    stream.write_all(b"6\r\nsecond\r\n0\r\n\r\n")
}

/// Redirects to `place` with a body of [`FLOOD`] chunks.
fn flood(stream: &mut TcpStream, place: &str) -> std::io::Result<()> {
    let head = format!("HTTP/1.1 302 Said\r\nLocation: {place}\r\nTransfer-Encoding: chunked\r\n\r\n");
    stream.write_all(head.as_bytes())?;
    let chunk = format!("{PADDING:x}\r\n{}\r\n", " ".repeat(PADDING));
    (0..FLOOD).try_for_each(|_| stream.write_all(chunk.as_bytes()))?;
    stream.write_all(b"0\r\n\r\n")
}

fn serve(stream: TcpStream) {
    let mut from = BufReader::new(stream);
    while let Some(request) = head(&mut from) {
        let taken = match &*request.line {
            "POST /echo" => Some(echo_chunks(&mut from)),
            "POST /count" => Some(count(&mut from)),
            _ => None,
        };
        match taken {
            Some(Some(())) => continue,
            Some(None) => return,
            None => {}
        }
        if request.line == "POST /early" {
            let _ = from.get_mut().write_all(b"HTTP/1.1 413 Said\r\nContent-Length: 8\r\n\r\ntoo much");
            // A connection that closes with bytes that nobody read loses the answer.
            let _ = std::io::copy(&mut from, &mut std::io::sink());
            return;
        }
        let Some(request) = whole(request, &mut from) else { return };
        if request.line == "GET /socket" {
            // The connection ends with the WebSocket.
            let _ = echo(&mut from, &request);
            return;
        }
        if let Some(place) = request.line.strip_prefix("GET /flood?") {
            if flood(from.get_mut(), place).is_err() {
                return;
            }
            continue;
        }
        if request.line == "GET /parts" {
            if in_parts(from.get_mut()).is_err() {
                return;
            }
            continue;
        }
        let (status, fields, body) = answer(&request);
        let length = body.len();
        let body = if request.line.starts_with("HEAD ") { "" } else { &body };
        let answer = format!("HTTP/1.1 {status} Said\r\n{fields}Content-Length: {length}\r\n\r\n{body}");
        if from.get_mut().write_all(answer.as_bytes()).is_err() {
            return;
        }
    }
}

/// The program with the place of its server, which starts here, when it asks for one.
pub fn with_server(source: String) -> String {
    if !source.starts_with("// @http") {
        return source;
    }
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let place = listener.local_addr().expect("an address").to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let stream = stream.expect("a connection");
            std::thread::spawn(move || serve(stream));
        }
    });
    source.replace(WRITTEN, &place)
}
