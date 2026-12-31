//! What the program asks of `tls`. The two sides wait for each other, so each one is a future of its own: one in each thread
//! on the sockets of the system, and both in one core on the engine.

use std::net::{IpAddr, Ipv6Addr};
use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

use rt_abi::calls::{Answer, Asked};
use rt_std_net::calls::{MODULE, Operation, serve};
use rt_x509::ext::GeneralName;
use rt_x509::generate::{CertificateParams, SERIAL_LEN, issue, self_signed};
use rt_x509::{Certificate, Name, PrivateKey, oid, pem};

use super::{LOCAL, NONE, asked, data, error, failure, now, read, read_exactly, waited, write};

const NAME: &str = "server.test";

/// A certificate with its key, in PEM.
pub struct Identity {
    certificate: Certificate,
    key: PrivateKey,
}

impl Identity {
    fn cert(&self) -> String {
        self.certificate.to_pem()
    }

    fn key(&self) -> String {
        pem::encode("PRIVATE KEY", &self.key.to_pkcs8())
    }
}

/// An authority, a server with two certificates and a client.
pub struct Parties {
    authority: Identity,
    server: Identity,
    renewed: Identity,
    client: Identity,
}

fn params(serial: u8, name: &str) -> CertificateParams {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("a time after 1970").as_secs();
    let now = i64::try_from(now).expect("seconds");
    let subject = Name::build(&[(oid::COMMON_NAME, name)]);
    CertificateParams::node([serial; SERIAL_LEN], subject, now - 3600, now + 3600)
}

impl Parties {
    pub fn new() -> Self {
        let key = PrivateKey::ed25519(&[1; 32]);
        let own = CertificateParams { ca: Some(None), ext_key_usage: Vec::new(), ..params(1, "authority") };
        let certificate = self_signed(&own, &key).expect("an authority");
        let authority = Identity { certificate, key };
        let issued = |serial: u8, name: &str| {
            let key = PrivateKey::ed25519(&[serial; 32]);
            let addresses = [IpAddr::from([127, 0, 0, 1]), Ipv6Addr::LOCALHOST.into()];
            let bytes = |address: IpAddr| match address {
                IpAddr::V4(v4) => v4.octets().to_vec(),
                IpAddr::V6(v6) => v6.octets().to_vec(),
            };
            let addresses = addresses.map(|address| GeneralName::Ip(bytes(address)));
            let names = [vec![GeneralName::Dns(name.to_owned())], addresses.to_vec()].concat();
            let params = CertificateParams { alt_names: names, ..params(serial, name) };
            let certificate = issue(&params, &key.public_key(), &authority.certificate, &authority.key);
            Identity { certificate: certificate.expect("a certificate"), key }
        };
        let (server, renewed, client) = (issued(2, NAME), issued(3, NAME), issued(4, "client.test"));
        Self { authority, server, renewed, client }
    }
}

/// What a client asks for beyond the defaults.
#[derive(Default)]
struct Wants<'a> {
    name: &'a str,
    ca: String,
    identity: Option<&'a Identity>,
    only_13: bool,
    is_insecure: bool,
    alpn: &'a [&'a str],
}

impl Wants<'_> {
    fn numbers(&self) -> Vec<i64> {
        let count = i64::try_from(self.alpn.len()).expect("a count");
        vec![self.only_13.into(), self.is_insecure.into(), 0, count]
    }

    fn texts(&self) -> Vec<String> {
        let cert = self.identity.map(Identity::cert).unwrap_or_default();
        let key = self.identity.map(Identity::key).unwrap_or_default();
        let mut texts = vec![self.name.to_owned(), self.ca.clone(), cert, key, String::new()];
        texts.extend(self.alpn.iter().map(ToString::to_string));
        texts
    }
}

/// Connects with TLS from the start.
async fn connect(port: i64, wants: &Wants<'_>) -> Result<Answer, Answer> {
    let texts = [vec![LOCAL.to_owned(), String::new()], wants.texts()].concat();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let numbers = [vec![port, 5_000_000_000, 1, NONE], wants.numbers()].concat();
    waited(Operation::ConnectTls, &numbers, &texts).await
}

fn new_server(identity: &Identity, client_ca: &str, needs_client: bool, alpn: &[&str]) -> i64 {
    let (cert, key) = (identity.cert(), identity.key());
    let count = i64::try_from(alpn.len()).expect("a count");
    let texts = [&[cert.as_str(), &key, client_ca, ""], alpn].concat();
    now(Operation::NewServer, &[0, needs_client.into(), count], &texts).expect("a configuration").numbers[0]
}

async fn accept(listener: i64, config: i64) -> Result<Answer, Answer> {
    let stream = waited(Operation::Accept, &[listener], &[]).await.expect("a connection").numbers[0];
    let secured = waited(Operation::AcceptTls, &[stream, config, 5_000_000_000], &[]).await;
    let gone = failure(waited(Operation::Read, &[stream], &[]).await);
    assert_eq!(gone, error("EBADF", "read"), "the connection under it is not of the program");
    secured
}

async fn close(stream: i64) {
    waited(Operation::Close, &[stream], &[]).await.expect("closed");
}

/// Answers what it gets until the end of the other side.
async fn echo(accepted: &Answer) {
    let stream = accepted.numbers[0];
    loop {
        let part = read(stream).await;
        if part.is_empty() {
            return close(stream).await;
        }
        write(stream, &part).await;
    }
}

/// The side of the server, which says its port once.
pub async fn serve_side(parties: &Parties, port: Sender<i64>) {
    let listener = now(Operation::Listen, &[0, NONE, 0], &[LOCAL]).expect("a listener");
    port.send(listener.numbers[1]).expect("somebody waits for the port");
    let listener = listener.numbers[0];
    let (first, same) = (
        new_server(&parties.server, "", false, &["h2", "http/1.1"]),
        new_server(&parties.server, "", false, &["h2", "http/1.1"]),
    );

    let accepted = accept(listener, first).await.expect("a handshake");
    assert_eq!((&accepted.numbers[5..], &accepted.texts[2..]), (&[1, 1, 0][..], &["http/1.1".to_owned()][..]));
    echo(&accepted).await;

    let (cert, key) = (parties.renewed.cert(), parties.renewed.key());
    now(Operation::Reload, &[first], &[&cert, &key]).expect("a new certificate");
    echo(&accept(listener, same).await.expect("a handshake with the new certificate")).await;

    let refused = failure(accept(listener, first).await);
    assert_eq!(refused, error("ERR_TLS_HANDSHAKE", "tls"), "a client that does not know the authority");

    let asking = new_server(&parties.server, &parties.authority.cert(), true, &[]);
    let known = accept(listener, asking).await.expect("a handshake with a certificate of the client");
    assert_eq!((known.numbers[6], known.numbers[7], known.texts[3].as_str()), (0, 1, "CN=client.test"));
    echo(&known).await;
    assert_eq!(failure(accept(listener, asking).await), error("ERR_TLS_HANDSHAKE", "tls"), "no certificate");

    // The last one leaves without a word.
    let plain = waited(Operation::Accept, &[listener], &[]).await.expect("a connection").numbers[0];
    close(plain).await;
    now(Operation::CloseListener, &[listener], &[]).expect("closed");
}

/// Sends through the connection and checks the echo, and its end.
async fn check_echo(stream: i64) {
    // More than one record of TLS.
    let long: Vec<u8> = (0..40_000_u32).map(|at| u8::try_from(at % 251).expect("a byte")).collect();
    write(stream, &long).await;
    assert_eq!(read_exactly(stream, long.len()).await, long);
    now(Operation::Shutdown, &[stream, 1], &[]).expect("no more writes");
    assert_eq!(read(stream).await, b"");
    let late = serve(asked(Operation::Write, &[stream], &[], b"late")).await;
    assert_eq!(failure(late), error("EPIPE", "write"));
    close(stream).await;
}

/// The side of the client.
pub async fn ask_side(parties: &Parties, port: i64) {
    let ca = parties.authority.cert();
    let known = || Wants { name: NAME, ca: ca.clone(), ..Wants::default() };

    // As STARTTLS, on a connection that is open.
    let plain =
        waited(Operation::Connect, &[port, NONE, 1, NONE], &[LOCAL, ""]).await.expect("a connection").numbers[0];
    let wants = Wants { alpn: &["http/1.1"], only_13: true, ..known() };
    let texts = wants.texts();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let numbers = [vec![plain, 5_000_000_000], wants.numbers()].concat();
    let mut first = waited(Operation::Upgrade, &numbers, &texts).await.expect("a handshake");
    assert_eq!((first.numbers[2], first.numbers[3], &first.numbers[5..8]), (4, port, &[1, 1, 1][..]));
    assert_eq!(first.texts[..5], [LOCAL, LOCAL, "http/1.1", "CN=server.test", "CN=authority"]);
    assert_eq!(first.texts[5..], ["DNS:server.test", "IP Address:127.0.0.1", "IP Address:::1"]);
    let own = &parties.server.certificate;
    assert_eq!(first.numbers[8..], [own.not_before, own.not_after, i64::try_from(own.der().len()).expect("a length")]);
    let der = Answer { bytes: std::mem::take(&mut first.bytes), ..Answer::default() };
    assert_eq!(data(der), own.der());
    check_echo(first.numbers[0]).await;

    // No certificate has the zone of an address.
    let second = connect(port, &Wants { name: "::1%lo", ..known() }).await.expect("a handshake");
    let der = Answer { bytes: second.bytes, ..Answer::default() };
    assert_eq!(data(der), parties.renewed.certificate.der(), "the certificate changed for every configuration");
    check_echo(second.numbers[0]).await;

    let unknown = connect(port, &Wants { name: NAME, ..Wants::default() }).await;
    assert_eq!(failure(unknown), error("ERR_TLS_CERT", "tls"));

    let with_own = Wants { name: LOCAL, identity: Some(&parties.client), ..known() };
    check_echo(connect(port, &with_own).await.expect("a handshake").numbers[0]).await;
    // In TLS 1.3 the client ends its handshake before the server says no.
    let refused = connect(port, &Wants { only_13: true, ..known() }).await.expect("its side of the handshake");
    let refused = failure(waited(Operation::Read, &[refused.numbers[0]], &[]).await);
    assert_eq!(refused, error("ERR_TLS_HANDSHAKE", "read"));

    assert_eq!(failure(connect(port, &known()).await), error("ERR_TLS_HANDSHAKE", "tls"), "nobody answers");
}

/// The options that say nothing or too much.
pub async fn check_options(parties: &Parties) {
    let config = |numbers: &[i64], texts: &[&str]| failure(now(Operation::NewServer, numbers, texts));
    let (cert, key, other) = (parties.server.cert(), parties.server.key(), parties.client.key());
    let wrong = error("ERR_TLS_CONFIG", "tls");
    assert_eq!(config(&[0, 0, 0], &["", &key, "", ""]), wrong);
    assert_eq!(config(&[0, 0, 0], &[&cert, "no key", "", ""]), wrong);
    assert_eq!(config(&[0, 0, 0], &[&cert, &other, "", ""]), wrong);
    assert_eq!(config(&[0, 1, 0], &[&cert, &key, "", ""]), wrong, "it asks for certificates of nobody");
    let long = "a".repeat(256);
    for name in ["", long.as_str()] {
        assert_eq!(config(&[0, 0, 1], &[&cert, &key, "", "", name]), wrong, "the length has one byte");
        let wants = Wants { name: NAME, alpn: &[name], ..Wants::default() };
        assert_eq!(failure(connect(1, &wants).await), wrong);
    }
    let stapled = Asked {
        bytes: vec![b"no response".to_vec()],
        ..asked(Operation::NewServer, &[0, 0, 0], &[&cert, &key, "", ""], b"")
    };
    assert_eq!(failure((MODULE.now)(stapled)), wrong, "no client would take it");
    let insecure = Wants { name: NAME, is_insecure: true, ..Wants::default() };
    assert_eq!(failure(connect(1, &insecure).await), wrong, "the environment does not allow it");
    rt_std_net::allow_unchecked();
    assert_ne!(failure(connect(1, &insecure).await), wrong, "a development build does");
}
