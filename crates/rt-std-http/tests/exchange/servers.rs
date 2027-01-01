//! Servers in threads: one that says what a script has, and one that speaks HTTP/1.1 and HTTP/2 over TLS.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rt_http_proto::http2::{negotiated, server_alpn};
use rt_http_proto::server::{Conn, Incoming, Response, Settings};
use rt_tls::conn::ENTROPY_LEN;
use rt_tls::{CertifiedKey, Connection, ServerConfig};
use rt_x509::ext::GeneralName;
use rt_x509::generate::{CertificateParams, SERIAL_LEN, issue, self_signed};
use rt_x509::{Certificate, Name, PrivateKey, oid};

/// The longest wait for something that has to happen.
const LONG: Duration = Duration::from_secs(20);
/// More than a client needs to read what came.
const APART: Duration = Duration::from_millis(200);

/// A server of this program.
pub struct Server {
    pub port: u16,
    seen: Arc<Mutex<Vec<String>>>,
    ended: Receiver<()>,
}

impl Server {
    /// The requests that came, as they were written.
    pub fn seen(&self) -> Vec<String> {
        self.seen.lock().expect("no thread failed").clone()
    }

    /// Waits until the server has closed `count` connections.
    pub fn wait_for_end(&self, count: usize) {
        (0..count).for_each(|_| self.ended.recv_timeout(LONG).expect("the end of a connection"));
    }
}

/// The next connection, whose client has to say something before [`LONG`].
fn accept(listener: &TcpListener) -> Option<TcpStream> {
    let (stream, _) = listener.accept().ok()?;
    // It fails when the client has left, which the first read says too.
    let _ = stream.set_read_timeout(Some(LONG));
    Some(stream)
}

/// Reads a request, with its body when `has_body`; nothing when the client left.
fn read_request(stream: &mut TcpStream, has_body: bool) -> Option<String> {
    let mut read = Vec::new();
    let mut block = [0; 4096];
    loop {
        let text = String::from_utf8_lossy(&read).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            if !has_body {
                return Some(text);
            }
            let length = head.lines().find_map(|line| {
                let (name, length) = line.split_once(": ")?;
                name.eq_ignore_ascii_case("content-length").then_some(length)
            });
            let is_chunked = head.contains("\r\nTransfer-Encoding: chunked");
            let is_whole = !is_chunked || body.ends_with("0\r\n\r\n");
            if is_whole && body.len() >= length.map_or(0, |length| length.parse().expect("a length")) {
                return Some(text);
            }
        }
        match stream.read(&mut block) {
            Ok(0) | Err(_) => return None,
            Ok(count) => read.extend_from_slice(&block[..count]),
        }
    }
}

/// A server that takes a connection for each script, and answers its requests with what the script says. With an empty
/// answer it leaves after the head of the request.
pub fn scripted(scripts: Vec<Vec<&'static str>>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (says, ended) = channel();
    let requests = Arc::clone(&seen);
    std::thread::spawn(move || {
        for script in scripts {
            let Some(mut stream) = accept(&listener) else { return };
            for answer in script {
                let Some(request) = read_request(&mut stream, !answer.is_empty()) else { break };
                requests.lock().expect("no thread failed").push(request);
                stream.write_all(answer.as_bytes()).expect("the client reads");
            }
            drop(stream);
            // The test may have ended.
            let _ = says.send(());
        }
    });
    Server { port, seen, ended }
}

/// A server that answers `answer` to the first request of each connection, and says it when it has sent `late` too, for
/// which nobody asked.
pub fn unasked(answer: &'static str, late: &'static str) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let (says, ended) = channel();
    std::thread::spawn(move || {
        let mut open = Vec::new();
        while let Some(mut stream) = accept(&listener) {
            if read_request(&mut stream, true).is_none() {
                continue;
            }
            let _ = stream.write_all(answer.as_bytes());
            // The client reads the two apart.
            std::thread::sleep(APART);
            let _ = stream.write_all(late.as_bytes());
            open.push(stream);
            let _ = says.send(());
        }
    });
    Server { port, seen: Arc::default(), ended }
}

/// A server that answers `answer` to the head of a request, waits until the client leaves and says it.
pub fn early(answer: &'static str) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let (says, ended) = channel();
    std::thread::spawn(move || {
        while let Some(mut stream) = accept(&listener) {
            let mut block = [0; 4096];
            let _ = stream.read(&mut block);
            let _ = stream.write_all(answer.as_bytes());
            while stream.read(&mut block).is_ok_and(|count| count > 0) {}
            let _ = says.send(());
        }
    });
    Server { port, seen: Arc::default(), ended }
}

/// An authority with a certificate for this machine.
pub struct Authority {
    certificate: Certificate,
    server: CertifiedKey,
}

fn params(serial: u8, name: &str) -> CertificateParams {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("a time after 1970").as_secs();
    let now = i64::try_from(now).expect("seconds");
    let subject = Name::build(&[(oid::COMMON_NAME, name)]);
    CertificateParams::node([serial; SERIAL_LEN], subject, now - 3600, now + 3600)
}

impl Authority {
    pub fn new() -> Self {
        let key = PrivateKey::ed25519(&[1; 32]);
        let own = CertificateParams { ca: Some(None), ext_key_usage: Vec::new(), ..params(1, "authority") };
        let certificate = self_signed(&own, &key).expect("an authority");
        let server_key = PrivateKey::ed25519(&[2; 32]);
        let names = vec![GeneralName::Ip(vec![127, 0, 0, 1])];
        let server = CertificateParams { alt_names: names, ..params(2, "server") };
        let issued = issue(&server, &server_key.public_key(), &certificate, &key).expect("a certificate");
        Self { certificate, server: CertifiedKey::new(vec![issued], server_key) }
    }

    pub fn pem(&self) -> String {
        self.certificate.to_pem()
    }
}

/// The target whose answer [`secure`] leaves in the middle, over HTTP/2, with a reset that names no error.
pub const CUT: &str = "/cut";

/// The target after whose answer [`secure`] leaves.
pub const LAST: &str = "/last";

/// Answers a request; the bytes that go after what `http` writes.
fn answer(incoming: Incoming, http: &mut Conn, version: &str) -> Vec<u8> {
    if let Incoming::Request { id, request } = incoming {
        if request.target == CUT {
            http.start_stream(id, 200, &[]);
            http.stream(id, b"half");
            // RST_STREAM with NO_ERROR (RFC 9113, section 6.4).
            return [&[0, 0, 4, 3, 0][..], &id.to_be_bytes(), &[0; 4]].concat();
        }
        let body = format!("{} {} {}", request.method, request.target, String::from_utf8_lossy(&request.body));
        let host = request.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case("host"));
        let host = host.map(|(_, host)| host.clone()).unwrap_or_default();
        let headers = vec![("x-http".to_owned(), version.to_owned()), ("x-host".to_owned(), host)];
        http.respond(id, Response { status: 200, headers, body: body.into_bytes() });
    }
    Vec::new()
}

/// Serves a connection until the client leaves.
fn serve(mut stream: TcpStream, config: Arc<ServerConfig>) -> std::io::Result<()> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("a time after 1970").as_millis();
    let now = i64::try_from(now).expect("a time");
    let mut tls = Connection::server(config, now, &[7; ENTROPY_LEN]);
    let (mut http, mut is_last) = (None, false);
    let mut block = [0; 16_384];
    loop {
        let count = stream.read(&mut block)?;
        if count == 0 {
            return Ok(());
        }
        let fed = tls.feed(&block[..count]);
        if fed.is_ok() && !tls.is_handshaking() {
            let protocol = negotiated(tls.alpn_protocol());
            let version = if tls.alpn_protocol() == Some(b"h2") { "2" } else { "1" };
            let http = http.get_or_insert_with(|| Conn::new(Some(protocol), Settings::default(), 0));
            let read = tls.read();
            let mut after = Vec::new();
            for incoming in http.feed(&read, 0) {
                is_last |= matches!(&incoming, Incoming::Request { request, .. } if request.target == LAST);
                after.extend(answer(incoming, http, version));
            }
            let pieces = std::iter::from_fn(|| Some(http.take_output()).filter(|piece| !piece.is_empty()));
            for piece in pieces.chain([after]) {
                tls.write(&piece).map_err(std::io::Error::other)?;
            }
        }
        stream.write_all(&tls.take_output())?;
        if is_last {
            return Ok(());
        }
        fed.map_err(std::io::Error::other)?;
    }
}

/// A server over TLS that answers with the method, the target and the body of the request.
pub fn secure(authority: &Authority) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let config = Arc::new(ServerConfig { alpn: server_alpn(), ..ServerConfig::new(authority.server.clone()) });
    let (says, ended) = channel();
    std::thread::spawn(move || {
        while let Some(stream) = accept(&listener) {
            let (config, says) = (Arc::clone(&config), says.clone());
            std::thread::spawn(move || {
                // A client that refuses the server leaves in the middle.
                let _ = serve(stream, config);
                let _ = says.send(());
            });
        }
    });
    Server { port, seen: Arc::default(), ended }
}
