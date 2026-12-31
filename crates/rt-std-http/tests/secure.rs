//! The TLS of the connections of a server, with the client of `rt-tls` at the other side.

use std::sync::{Arc, Mutex};

use rt_http_proto::http2::Protocol;
use rt_std_http::secure::{Agreed, Opened, PROTOCOLS, Secure, Tls};
use rt_std_net::acme::Solver;
use rt_std_net::acme::challenges::{ALPN, Kind, Proof};
use rt_std_net::acme::site::Site;
use rt_tls::{ClientConfig, Connection, ENTROPY_LEN, Trust};

const DOMAIN: &str = "shop.example";
const NOW_MS: i64 = 1_800_000_000_000;

fn site() -> Site {
    Site::new(DOMAIN, vec![Kind::TlsAlpn01], PROTOCOLS.map(<[u8]>::to_vec).to_vec()).expect("a site")
}

fn client(protocols: &[&[u8]]) -> Connection {
    let trust = Trust { is_unchecked: true, ..Trust::anchors(Vec::new()) };
    let alpn = protocols.iter().map(|name| name.to_vec()).collect();
    let config = Arc::new(ClientConfig { alpn, ..ClientConfig::new(trust) });
    Connection::client(config, Some(DOMAIN), NOW_MS, &[1; ENTROPY_LEN], None).expect("a client")
}

/// The two sides after their handshake, and what they agreed on.
fn open(site: &Site, protocols: &[&[u8]]) -> (Connection, Secure, Agreed) {
    let (mut client, mut server) = (client(protocols), Secure::new(site.config()).expect("random bytes"));
    assert!(!server.send(b"early"), "nothing goes before the handshake ends");
    for _ in 0..4 {
        let opened = server.receive(&client.take_output());
        client.feed(&server.take_output()).expect("the client goes on");
        if let Some(agreed) = opened.agreed {
            assert!(opened.bytes.is_empty() && !opened.is_over);
            return (client, server, agreed);
        }
    }
    panic!("the handshake does not end");
}

#[test]
fn the_client_chooses_the_protocol() {
    let site = site();
    let cases: [(&[&[u8]], Protocol); 4] = [
        (&PROTOCOLS, Protocol::Http2),
        (&[b"http/1.1", b"h2"], Protocol::Http2),
        (&[b"http/1.1"], Protocol::Http1),
        (&[], Protocol::Http1),
    ];
    for (protocols, expected) in cases {
        assert_eq!(open(&site, protocols).2, Agreed::Http(expected), "{protocols:?}");
    }
}

#[test]
fn both_sides_talk_until_one_says_that_it_ends() {
    let (mut client, mut server, _) = open(&site(), &PROTOCOLS);
    client.write(b"question").expect("sent");
    let opened = Opened { bytes: b"question".to_vec(), ..Opened::default() };
    assert_eq!(server.receive(&client.take_output()), opened);
    assert!(server.send(b"answer") && !server.is_spent());
    client.feed(&server.take_output()).expect("an answer");
    assert_eq!(client.read(), b"answer");
    client.write(b"last").expect("sent");
    client.close().expect("closed");
    let opened = Opened { bytes: b"last".to_vec(), is_over: true, ..Opened::default() };
    assert_eq!(server.receive(&client.take_output()), opened);
    server.close();
    client.feed(&server.take_output()).expect("the end");
    assert!(client.peer_closed());
    assert!(!server.send(b"late"));
}

#[test]
fn bytes_that_are_not_of_tls_end_the_connection_with_an_alert() {
    let mut server = Secure::new(site().config()).expect("random bytes");
    let opened = server.receive(b"GET / HTTP/1.1\r\nhost: shop.example\r\n\r\n");
    assert_eq!(opened, Opened { is_over: true, ..Opened::default() });
    assert_eq!(server.take_output().first(), Some(&21), "an alert");
}

#[test]
fn the_authority_finds_the_proof_of_a_domain_and_nothing_else() {
    let site = site();
    let (token, authorization) = ("abc".to_owned(), "abc.def".to_owned());
    let proof = Proof { kind: Kind::TlsAlpn01, domain: DOMAIN.to_owned(), token, authorization };
    // The proof is shown at once.
    drop(site.show(&proof));
    assert_eq!(open(&site, &[ALPN]).2, Agreed::Proof);
}

#[test]
fn a_server_gives_its_protocols_with_the_certificate_of_another() {
    let site = Arc::new(site());
    let current = Arc::new(Mutex::new(site.config()));
    let given = Arc::clone(&current);
    let of_server = move || Arc::clone(&given.lock().expect("a certificate"));
    let tls = Tls::new(of_server, false);
    let first = tls.config();
    assert_eq!(first.alpn, [b"http/1.1"]);
    assert!(Arc::ptr_eq(&first, &tls.config()), "it is made once for each certificate");
    *current.lock().expect("a certificate") = Arc::new((*site.config()).clone());
    assert!(!Arc::ptr_eq(&first, &tls.config()), "the certificate is another one");
    assert_eq!(Tls::new(move || site.config(), true).config().alpn, PROTOCOLS);
}
