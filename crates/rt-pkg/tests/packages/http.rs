//! The client of HTTP: addresses, redirections, connections that wait and TLS.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use rt_crypto::ec::NamedCurve;
use rt_http_proto::http1::{Request, Response};
use rt_pkg::http::{Address, Client};
use rt_tls::{CertifiedKey, Connection, ENTROPY_LEN, ServerConfig, Trust};
use rt_x509::ext::GeneralName;
use rt_x509::generate::{self, CertificateParams};
use rt_x509::{Certificate, Name, PrivateKey, oid};

use rt_pkg_test::{Asked, encode, head, serve};

fn get(client: &mut Client, address: &str) -> Result<Response, String> {
    client.send(address, &Request::new("GET", "/"), 1 << 20)
}

fn client() -> Client {
    Client::trusting(Trust::anchors(Vec::new()))
}

#[test]
fn an_address_has_its_parts() {
    let parsed = |text| Address::parse(text).map(|a| (a.is_secure, a.host, a.port, a.target));
    let of = |secure, host: &str, port, target: &str| Some((secure, host.to_owned(), port, target.to_owned()));
    assert_eq!(parsed("https://a.example"), of(true, "a.example", 443, "/"));
    assert_eq!(parsed("http://a.example:81/b?c=d"), of(false, "a.example", 81, "/b?c=d"));
    assert_eq!(parsed("http://a.example?c"), of(false, "a.example", 80, "/?c"));
    assert_eq!(parsed("https://[::1]:8443/x"), of(true, "[::1]", 8443, "/x"));
    assert_eq!(parsed("https://[::1]"), of(true, "[::1]", 443, "/"));
    for wrong in
        ["a.example", "ftp://a", "https://", "https://u:p@a", "https://a:x", "https://a/b c", "https://a:99999"]
    {
        assert_eq!(parsed(wrong), None, "{wrong}");
    }
}

#[test]
fn a_connection_serves_several_requests() {
    static OPENED: AtomicUsize = AtomicUsize::new(0);
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("an address"));
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            OPENED.fetch_add(1, Ordering::Relaxed);
            // Two answers for each connection, and then it closes without a word.
            for _ in 0..2 {
                let Some(asked) = head(&mut stream) else { break };
                let _ = stream.write_all(&encode(&(200, Vec::new(), asked.line.into_bytes())));
            }
        }
    });
    let mut client = client();
    for n in 0..4 {
        let answer = get(&mut client, &format!("{address}/{n}")).expect("an answer");
        assert_eq!(answer.body, format!("GET /{n} HTTP/1.1").into_bytes());
    }
    assert_eq!(OPENED.load(Ordering::Relaxed), 2);
}

#[test]
fn a_redirection_keeps_the_key_at_home() {
    let show = |asked: &Asked| (200, Vec::new(), asked.fields.join("\n").into_bytes());
    let other = serve(show);
    let there = other.clone();
    let first = serve(move |asked| match asked.line.split(' ').nth(1) {
        Some("/here") => (302, vec!["Location: /last".to_owned()], Vec::new()),
        Some("/there") => (307, vec![format!("Location: {there}/last")], Vec::new()),
        Some("/round") => (301, vec!["Location: /round".to_owned()], Vec::new()),
        Some("/wrong") => (301, vec!["Location: file:///etc".to_owned()], Vec::new()),
        _ => show(asked),
    });
    let mut client = client();
    let mut ask = |path: &str| {
        let request = Request::new("GET", "/").header("Authorization", "Bearer x");
        client.send(&format!("{first}{path}"), &request, 1 << 20)
    };
    let fields = |answer: Result<Response, String>| String::from_utf8(answer.expect("an answer").body).expect("UTF-8");
    let here = fields(ask("/here"));
    assert!(here.contains("Authorization: Bearer x") && here.contains(&first["http://".len()..]), "{here}");
    let there = fields(ask("/there"));
    assert!(!there.contains("Bearer") && there.contains(&other["http://".len()..]), "{there}");
    assert!(ask("/round").expect_err("a circle").contains("without an end"));
    assert!(ask("/wrong").expect_err("a file").contains("not a place to go on to"));
}

#[test]
fn a_change_does_not_follow_a_redirection() {
    let address = serve(|_| (307, vec!["Location: /last".to_owned()], Vec::new()));
    let answer = client().send(&address, &Request::new("PUT", "/").body(vec![1]), 1 << 20);
    assert_eq!(answer.expect("an answer").status, 307);
}

#[test]
fn an_answer_that_does_not_come_says_why() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let gone = format!("http://{}", listener.local_addr().expect("an address"));
    drop(listener);
    assert!(get(&mut client(), &gone).expect_err("nobody").contains("cannot connect to `127.0.0.1`"));
    assert!(get(&mut client(), "nothing").expect_err("no address").contains("is not an address of HTTP"));
    let long = serve(|_| (200, Vec::new(), vec![0; 2 << 20]));
    assert!(get(&mut client(), &long).is_err());
}

fn now() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970");
    i64::try_from(now.as_secs()).expect("a date")
}

fn params(name: &str) -> CertificateParams {
    let name = Name::build(&[(oid::COMMON_NAME, name)]);
    CertificateParams::node([7; 16], name, now() - 60, now() + 86_400)
}

fn key(seed: u8) -> PrivateKey {
    PrivateKey::generate_ec(NamedCurve::P256, &[seed; 40]).expect("a key")
}

/// An authority, and the key of a server that it vouches for as `localhost`.
fn identity() -> (Certificate, CertifiedKey) {
    let mut ca = params("CA");
    ca.ca = Some(None);
    ca.ext_key_usage.clear();
    let ca = generate::self_signed(&ca, &key(1)).expect("an authority");
    let mut own = params("localhost");
    own.alt_names = vec![GeneralName::Dns("localhost".into())];
    let own = generate::issue(&own, &key(2).public_key(), &ca, &key(1)).expect("a certificate");
    (ca, CertifiedKey::new(vec![own], key(2)))
}

/// A connection of TLS as a stream of its text.
struct Secret(TcpStream, Connection, Vec<u8>);

impl Read for Secret {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.2.is_empty() {
            self.0.write_all(&self.1.take_output())?;
            let mut piece = [0; 4096];
            let count = self.0.read(&mut piece)?;
            if count == 0 || self.1.feed(&piece[..count]).is_err() {
                return Ok(0);
            }
            self.2 = self.1.read();
        }
        let count = out.len().min(self.2.len());
        out[..count].copy_from_slice(&self.2[..count]);
        self.2.drain(..count);
        Ok(count)
    }
}

#[test]
fn a_secure_answer_needs_a_certificate_that_is_trusted() {
    let (ca, identity) = identity();
    let config = Arc::new(ServerConfig::new(identity));
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("an address").port();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tls = Connection::server(Arc::clone(&config), now() * 1000, &[9; ENTROPY_LEN]);
            let mut secret = Secret(stream, tls, Vec::new());
            while let Some(asked) = head(&mut secret) {
                // `/cut` ends in the middle of the answer.
                let answer = encode(&(200, Vec::new(), vec![b'x'; 100_000]));
                let is_cut = asked.line.contains("/cut");
                secret.1.write(if is_cut { &answer[..50_000] } else { &answer }).expect("it is sent");
                let _ = secret.0.write_all(&secret.1.take_output());
                if is_cut {
                    break;
                }
            }
        }
    });
    let address = format!("https://localhost:{port}");
    let mut trusting = Client::trusting(Trust::anchors(vec![ca]));
    for _ in 0..2 {
        assert_eq!(get(&mut trusting, &address).expect("an answer").body.len(), 100_000);
    }
    assert!(get(&mut trusting, &format!("{address}/cut")).expect_err("half").contains("cut"));
    assert!(get(&mut client(), &address).is_err());
    assert!(Client::new().is_ok());
}
