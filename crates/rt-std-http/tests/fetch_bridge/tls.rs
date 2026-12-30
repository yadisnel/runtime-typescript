//! The same server with TLS (032 FR-004, FR-007), whose client is `rt-tls`.

use std::io::{self, BufRead as _, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use rt_crypto::ec::NamedCurve;
use rt_http_proto::http2::{PREFACE, kind as frames};
use rt_std_http::https::{self, Served};
use rt_tls::{ClientConfig, Connection, ENTROPY_LEN, Trust};
use rt_x509::ext::GeneralName;
use rt_x509::generate::{CertificateParams, self_signed};
use rt_x509::pem::{encode, label};
use rt_x509::{Name, PrivateKey};

use super::{LARGE, START, Server, answer, answer_bytes, film, frame, free_port, start_with};

/// The variable with the port of plain HTTP of a server with TLS.
const VARIABLE: &str = "RT_FETCH_BRIDGE_TLS";
const DOMAIN: &str = "a.test";
/// In 2100.
const ENDS: i64 = 4_102_444_800;

/// The certificate of the server that this process is, when it has TLS.
pub(super) fn served(folder: &Path) -> Option<&'static Served> {
    let http_port = std::env::var(VARIABLE).ok()?;
    let key = PrivateKey::generate_ec(NamedCurve::P256, &[7; 40]).expect("a key");
    let mut params = CertificateParams::node([7; 16], Name::build(&[]), 0, ENDS);
    params.alt_names = vec![GeneralName::Dns(DOMAIN.to_owned())];
    let certificate = self_signed(&params, &key).expect("a certificate");
    let write = |name: &str, text: String| {
        let path = folder.join(name);
        std::fs::write(&path, text).expect("written");
        path.into_os_string().into_string().expect("a text")
    };
    let cert = write("cert.pem", encode(label::CERTIFICATE, certificate.der()));
    let key = write("key.pem", encode(label::PRIVATE_KEY, &key.to_pkcs8()));
    https::served(|name| match name {
        "tls.cert" => Some(cert.as_str()),
        "tls.key" => Some(key.as_str()),
        "tls.http_port" => Some(http_port.as_str()),
        _ => None,
    })
    .expect("a certificate")
}

/// The side of the client of a connection.
struct Secured {
    stream: TcpStream,
    state: Connection,
    opened: Vec<u8>,
}

impl Secured {
    fn connect(server: &Server, protocols: &[&[u8]]) -> Self {
        let stream = TcpStream::connect(("127.0.0.1", server.1)).expect("a connection");
        stream.set_read_timeout(Some(START)).expect("a limit");
        let trust = Trust { is_unchecked: true, ..Trust::anchors(Vec::new()) };
        let alpn = protocols.iter().map(|name| name.to_vec()).collect();
        let config = Arc::new(ClientConfig { alpn, ..ClientConfig::new(trust) });
        let state = Connection::client(config, Some(DOMAIN), https::now() * 1000, &[9; ENTROPY_LEN], None);
        let mut client = Self { stream, state: state.expect("a client"), opened: Vec::new() };
        while client.state.is_handshaking() {
            client.flush().expect("sent");
            assert!(client.feed().expect("the handshake goes on"), "the server closes");
        }
        client.flush().expect("sent");
        client
    }

    /// Takes what comes next; whether there was something.
    fn feed(&mut self) -> io::Result<bool> {
        let mut sealed = vec![0; 1 << 16];
        let length = self.stream.read(&mut sealed)?;
        self.state.feed(&sealed[..length]).map_err(io::Error::other)?;
        self.opened.extend(self.state.read());
        Ok(length > 0)
    }
}

impl Read for Secured {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while self.opened.is_empty() {
            if self.state.peer_closed() {
                return Ok(0);
            }
            if !self.feed()? {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
        }
        let length = buffer.len().min(self.opened.len());
        buffer[..length].copy_from_slice(&self.opened[..length]);
        self.opened.drain(..length);
        Ok(length)
    }
}

impl Write for Secured {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.state.write(data).map_err(io::Error::other)?;
        self.flush()?;
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.write_all(&self.state.take_output())
    }
}

fn connect(server: &Server) -> BufReader<Secured> {
    BufReader::new(Secured::connect(server, &[b"http/1.1"]))
}

fn get(connection: &mut BufReader<Secured>, path: &str) {
    let request = format!("GET {path} HTTP/1.1\r\nHost: a.test\r\n\r\n");
    connection.get_mut().write_all(request.as_bytes()).expect("sent");
}

fn requests_have_a_url_with_https(server: &Server) {
    let mut connection = connect(server);
    for _ in 0..2 {
        get(&mut connection, "/a?b");
        let (status, headers, body) = answer(&mut connection);
        assert_eq!((status.as_str(), body.as_str()), ("HTTP/1.1 201 Made", "GET https://a.test/a?b \"\" true"));
        assert!(headers.contains(&"strict-transport-security: max-age=31536000".to_owned()), "{headers:?}");
    }
}

fn bodies_that_no_socket_takes_at_once(server: &Server) {
    let mut connection = connect(server);
    get(&mut connection, "/large");
    let (_, _, body) = answer_bytes(&mut connection);
    assert!(body.len() == LARGE && body.iter().all(|byte| *byte == b'x'), "{} bytes", body.len());
    // The kernel does not send this file, since it has to be sealed.
    get(&mut connection, "/_a/b.22222222.png");
    let (_, _, body) = answer_bytes(&mut connection);
    assert!(body == film(), "{} bytes", body.len());
    get(&mut connection, "/a");
    assert_eq!(answer(&mut connection).0, "HTTP/1.1 201 Made");
}

fn the_client_chooses_http2(server: &Server) {
    let mut client = Secured::connect(server, &[b"h2", b"http/1.1"]);
    assert_eq!(client.state.alpn_protocol(), Some(&b"h2"[..]));
    client.write_all(&[PREFACE, &frame(frames::SETTINGS, 0, 0, &[])].concat()).expect("sent");
    let mut head = [0; 9];
    client.read_exact(&mut head).expect("a frame");
    assert_eq!(head[3], frames::SETTINGS);
}

fn an_end_is_told_to_the_client(server: &Server) {
    let mut connection = connect(server);
    let request = b"GET /a HTTP/1.1\r\nHost: a.test\r\nConnection: close\r\n\r\n";
    connection.get_mut().write_all(request).expect("sent");
    let _ = answer(&mut connection);
    let mut rest = Vec::new();
    connection.read_to_end(&mut rest).expect("the end is of the server and not of who cuts the connection");
    assert!(rest.is_empty());
}

fn plain(port: u16, bytes: &[u8]) -> BufReader<TcpStream> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("a connection");
    stream.set_read_timeout(Some(START)).expect("a limit");
    stream.write_all(bytes).expect("sent");
    BufReader::new(stream)
}

fn clients_without_tls(server: &Server) {
    let mut all = Vec::new();
    plain(server.1, b"GET / HTTP/1.1\r\nHost: a.test\r\n\r\n").read_to_end(&mut all).expect("the end");
    assert_eq!(all.first(), Some(&21), "an alert and nothing of HTTP");
    // One that says nothing does not stay.
    let begin = Instant::now();
    let mut silent = plain(server.1, b"");
    silent.read_to_end(&mut Vec::new()).expect("the end");
    assert!(begin.elapsed() < START);
}

fn plain_http_leads_to_https(server: &Server, port: u16) {
    let host = format!("a.test:{port}");
    let mut connection = plain(port, format!("GET /a?b HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes());
    let mut status = String::new();
    connection.read_line(&mut status).expect("a line");
    assert_eq!(status, "HTTP/1.1 308 Permanent Redirect\r\n");
    let headers: Vec<String> = connection.lines().map_while(Result::ok).take_while(|line| !line.is_empty()).collect();
    assert!(headers.contains(&format!("Location: https://a.test:{}/a?b", server.1)), "{headers:?}");
}

pub(super) fn a_server_with_tls() {
    let port = free_port();
    let server = start_with(&[(VARIABLE, port.to_string())]);
    requests_have_a_url_with_https(&server);
    bodies_that_no_socket_takes_at_once(&server);
    the_client_chooses_http2(&server);
    an_end_is_told_to_the_client(&server);
    clients_without_tls(&server);
    plain_http_leads_to_https(&server, port);
    println!("the server answers over TLS: ok");
}
