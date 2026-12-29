//! What a handshake must not carry over from an earlier session, and what a peer sends too much of.

use std::sync::Arc;

use rt_crypto::ec::NamedCurve;
use rt_tls::keyschedule::Secret;
use rt_tls::suites::SignatureScheme;
use rt_tls::{
    Alert, CertifiedKey, ClientAuth, ClientConfig, Connection, ENTROPY_LEN, Error, ProofIdentity,
    ServerConfig, Ticket, Trust, Version,
};
use rt_x509::ext::{GeneralName, key_usage};
use rt_x509::generate::{self, CertificateParams};
use rt_x509::{Certificate, Name, PrivateKey, oid};

const NOW_MS: i64 = 1_800_000_000_000;
const NOW: i64 = NOW_MS / 1000;
const HOUR: i64 = 3_600;
const HOST: &str = "node1.cluster.test";

struct Pki {
    ca: Certificate,
    key: PrivateKey,
}

fn ec(seed: u8) -> PrivateKey {
    PrivateKey::generate_ec(NamedCurve::P256, &[seed; 40]).expect("a key")
}

fn params(serial: u8, cn: &str, not_after: i64) -> CertificateParams {
    let name = Name::build(&[(oid::COMMON_NAME, cn)]);
    CertificateParams::node([serial; 16], name, NOW - HOUR, not_after)
}

fn pki(seed: u8) -> Pki {
    let key = ec(seed);
    let p = CertificateParams {
        ca: Some(None),
        ext_key_usage: Vec::new(),
        ..params(seed, "CA", NOW + 100 * HOUR)
    };
    Pki { ca: generate::self_signed(&p, &key).expect("a CA"), key }
}

fn issue(pki: &Pki, key: PrivateKey, p: CertificateParams) -> CertifiedKey {
    let p = CertificateParams { alt_names: vec![GeneralName::Dns(HOST.into())], ..p };
    let cert = generate::issue(&p, &key.public_key(), &pki.ca, &pki.key).expect("a certificate");
    CertifiedKey::new(vec![cert], key)
}

fn server(pki: &Pki) -> ServerConfig {
    ServerConfig {
        client_auth: ClientAuth::Optional,
        trust: Trust::anchors(vec![pki.ca.clone()]),
        ticket_key: Some(Secret(vec![8; 32])),
        ..ServerConfig::new(issue(pki, ec(50), params(7, HOST, NOW + 50 * HOUR)))
    }
}

fn client(pki: &Pki) -> ClientConfig {
    ClientConfig::new(Trust::anchors(vec![pki.ca.clone()]))
}

type Outcome = (Result<(), Error>, Result<(), Error>);

fn pump(c: &mut Connection, s: &mut Connection) -> Outcome {
    let (mut rc, mut rs) = (Ok(()), Ok(()));
    for _ in 0..20 {
        let (to_server, to_client) = (c.take_output(), s.take_output());
        if to_server.is_empty() && to_client.is_empty() {
            break;
        }
        if !to_server.is_empty() && rs.is_ok() {
            rs = s.feed(&to_server);
        }
        if !to_client.is_empty() && rc.is_ok() {
            rc = c.feed(&to_client);
        }
    }
    (rc, rs)
}

fn connect(
    cc: &ClientConfig,
    sc: &ServerConfig,
    now_ms: i64,
    ticket: Option<Ticket>,
) -> (Connection, Connection, Outcome) {
    let mut c =
        Connection::client(Arc::new(cc.clone()), Some(HOST), now_ms, &[1; ENTROPY_LEN], ticket)
            .expect("a client");
    let mut s = Connection::server(Arc::new(sc.clone()), now_ms, &[2; ENTROPY_LEN]);
    let r = pump(&mut c, &mut s);
    (c, s, r)
}

fn ticket(cc: &ClientConfig, sc: &ServerConfig) -> Ticket {
    let (mut c, _, r) = connect(cc, sc, NOW_MS, None);
    assert_eq!(r, (Ok(()), Ok(())));
    c.take_tickets().remove(0)
}

#[test]
fn a_ticket_does_not_replace_the_client_certificate() {
    let p = pki(1);
    let sc = server(&p);
    let anonymous = ticket(&client(&p), &sc);
    let required = ServerConfig { client_auth: ClientAuth::Required, ..sc.clone() };
    let (c, _, r) = connect(&client(&p), &required, NOW_MS, Some(anonymous.clone()));
    assert!(!c.is_resumed());
    assert_eq!(r.1, Err(Error::Local(Alert::CertificateRequired)));
    let (c, _, r) = connect(&client(&p), &sc, NOW_MS, Some(anonymous));
    assert!(c.is_resumed());
    assert_eq!(r, (Ok(()), Ok(())));
    // A session with a client certificate on a server that asks for none.
    let known = ClientConfig {
        identity: Some(issue(&p, ec(3), params(3, "client", NOW + 50 * HOUR))),
        ..client(&p)
    };
    let named = ticket(&known, &sc);
    let none = ServerConfig { client_auth: ClientAuth::None, ..sc };
    let (c, s, r) = connect(&known, &none, NOW_MS, Some(named));
    assert_eq!(r, (Ok(()), Ok(())));
    assert!(!c.is_resumed() && s.peer_certificates().is_empty());
}

#[test]
fn a_ticket_does_not_outlive_the_client_certificate_or_its_authority() {
    let p = pki(1);
    let sc = server(&p);
    let known = ClientConfig {
        identity: Some(issue(&p, ec(3), params(3, "client", NOW + HOUR))),
        ..client(&p)
    };
    let kept = ticket(&known, &sc);
    let (c, s, r) = connect(&known, &sc, NOW_MS, Some(kept.clone()));
    assert_eq!(r, (Ok(()), Ok(())));
    assert!(c.is_resumed());
    assert_eq!(s.peer_certificates()[0].subject.to_rfc4514(), "CN=client");
    let later = NOW_MS + 2 * HOUR * 1000;
    let (c, _, r) = connect(&known, &sc, later, Some(kept.clone()));
    assert!(!c.is_resumed());
    assert_eq!(r.1, Err(Error::Certificate(rt_x509::Error::Expired)));
    let moved = ServerConfig { trust: Trust::anchors(vec![pki(9).ca]), ..sc };
    let (c, _, r) = connect(&known, &moved, NOW_MS, Some(kept));
    assert!(!c.is_resumed());
    assert_eq!(r.1, Err(Error::Certificate(rt_x509::Error::UnknownIssuer)));
}

#[test]
fn a_ticket_does_not_outlive_the_server_certificate_or_its_authority() {
    let p = pki(1);
    let short =
        ServerConfig { identity: issue(&p, ec(50), params(7, HOST, NOW + HOUR)), ..server(&p) };
    let kept = ticket(&client(&p), &short);
    let later = NOW_MS + 2 * HOUR * 1000;
    let (c, _, r) = connect(&client(&p), &server(&p), later, Some(kept.clone()));
    assert_eq!(r, (Ok(()), Ok(())));
    assert!(!c.is_resumed());
    let stranger = ClientConfig::new(Trust::anchors(vec![pki(9).ca]));
    let (c, _, r) = connect(&stranger, &short, NOW_MS, Some(kept));
    assert!(!c.is_resumed());
    assert_eq!(r.0, Err(Error::Certificate(rt_x509::Error::UnknownIssuer)));
}

#[test]
fn only_the_validated_path_is_kept_of_what_the_peer_sends() {
    let p = pki(1);
    let mut sc = server(&p);
    sc.identity.chain.push(pki(9).ca);
    let (c, _, r) = connect(&client(&p), &sc, NOW_MS, None);
    assert_eq!(r, (Ok(()), Ok(())));
    let kept: Vec<&[u8]> = c.peer_certificates().iter().map(Certificate::der).collect();
    assert_eq!(kept, [sc.identity.chain[0].der(), p.ca.der()]);
}

#[test]
fn a_client_with_a_long_chain_gets_a_connection() {
    // More certificates than a ticket holds: a client that a CA vouches for must not stop the server.
    let p = pki(1);
    let mut identity = issue(&p, ec(3), params(3, "client", NOW + 50 * HOUR));
    let filler = pki(9).ca;
    let count = 70_000 / filler.der().len() + 1;
    identity.chain.extend(std::iter::repeat_n(filler, count));
    let known = ClientConfig { identity: Some(identity), ..client(&p) };
    let (_, s, r) = connect(&known, &server(&p), NOW_MS, None);
    assert_eq!(r, (Ok(()), Ok(())));
    assert_eq!(s.peer_certificates().len(), 2);
}

#[test]
fn a_certificate_that_may_not_sign_does_not_authenticate() {
    let p = pki(1);
    let limited = |cn: &str| CertificateParams {
        key_usage: Some(key_usage::KEY_ENCIPHERMENT),
        ..params(4, cn, NOW + 50 * HOUR)
    };
    for v in [Version::Tls13, Version::Tls12] {
        let cc = ClientConfig { min_version: Version::Tls12, max_version: v, ..client(&p) };
        let sc = ServerConfig { min_version: Version::Tls12, ..server(&p) };
        let refused = Err(Error::Certificate(rt_x509::Error::KeyUsage));
        let bad = ServerConfig { identity: issue(&p, ec(50), limited(HOST)), ..sc.clone() };
        assert_eq!(connect(&cc, &bad, NOW_MS, None).2.0, refused, "{v:?}");
        let bad = ClientConfig { identity: Some(issue(&p, ec(3), limited("client"))), ..cc };
        assert_eq!(connect(&bad, &sc, NOW_MS, None).2.1, refused, "{v:?}");
    }
}

#[test]
fn the_server_name_goes_without_its_final_dot() {
    let p = pki(1);
    let name = format!("{HOST}.");
    let mut c =
        Connection::client(Arc::new(client(&p)), Some(&name), NOW_MS, &[1; ENTROPY_LEN], None)
            .expect("a client");
    let mut s = Connection::server(Arc::new(server(&p)), NOW_MS, &[2; ENTROPY_LEN]);
    assert_eq!(pump(&mut c, &mut s), (Ok(()), Ok(())));
    assert_eq!(s.server_name(), Some(HOST));
}

#[test]
fn a_key_too_short_for_a_hash_signs_with_another() {
    let pem = include_str!("data/rsa1024.pem");
    let p = pki(1);
    let key = PrivateKey::from_pem(pem, None).expect("a key");
    let sc = ServerConfig {
        identity: issue(&p, key.clone(), params(7, HOST, NOW + 50 * HOUR)),
        ..server(&p)
    };
    assert_eq!(connect(&client(&p), &sc, NOW_MS, None).2, (Ok(()), Ok(())));
    // SHA-512 first in the peer's list.
    for choose in [rt_tls::kx::choose_scheme, rt_tls::tls12::choose_scheme] {
        assert_eq!(choose(&key, &[0x0806, 0x0805]).map(SignatureScheme::code), Some(0x0805));
        assert_eq!(choose(&key, &[0x0806]), None);
    }
}

#[test]
fn the_limits_of_an_anchor_count_in_a_handshake() {
    let p = pki(1);
    let limits = vec![rt_x509::AnchorLimits {
        anchor: p.ca.fingerprint_sha256(),
        issued_until: Some(NOW - 2 * HOUR),
        permitted_dns: Vec::new(),
    }];
    let cc = ClientConfig::new(Trust { limits, ..Trust::anchors(vec![p.ca.clone()]) });
    let (_, _, r) = connect(&cc, &server(&p), NOW_MS, None);
    assert_eq!(r.0, Err(Error::Certificate(rt_x509::Error::UnknownIssuer)));
}

#[test]
fn a_trust_without_checks_takes_any_certificate_of_the_server() {
    let (known, stranger) = (pki(1), pki(2));
    // It ended an hour ago, and another authority signs it.
    let old = issue(&stranger, ec(51), params(8, "other", NOW - HOUR / 2));
    let sc = ServerConfig::new(old);
    let checked = client(&known);
    let (c, _, r) = connect(&checked, &sc, NOW_MS, None);
    assert!(matches!(r.0, Err(Error::Certificate(_))) && c.is_failed(), "{r:?}");
    let trust = Trust { is_unchecked: true, ..Trust::anchors(Vec::new()) };
    for max_version in [Version::Tls12, Version::Tls13] {
        let cc = ClientConfig {
            max_version,
            min_version: Version::Tls12,
            ..ClientConfig::new(trust.clone())
        };
        let sc = ServerConfig { min_version: Version::Tls12, ..sc.clone() };
        let (c, _, r) = connect(&cc, &sc, NOW_MS, None);
        assert_eq!(r, (Ok(()), Ok(())));
        assert_eq!(c.peer_certificates().len(), 1);
    }
}

#[test]
fn a_proof_goes_to_who_offers_its_protocol_for_its_name() {
    const PROTOCOL: &[u8] = b"acme-tls/1";
    let p = pki(1);
    let proof = issue(&p, ec(52), params(9, "proof", NOW + HOUR));
    let sc = ServerConfig {
        client_auth: ClientAuth::Required,
        min_version: Version::Tls12,
        alpn: vec![b"h2".to_vec()],
        proofs: vec![ProofIdentity {
            protocol: PROTOCOL.to_vec(),
            name: HOST.into(),
            identity: proof,
        }],
        ..server(&p)
    };
    let asks = |alpn: &[u8], max_version| ClientConfig {
        alpn: vec![alpn.to_vec()],
        min_version: Version::Tls12,
        max_version,
        ..client(&p)
    };
    for version in [Version::Tls12, Version::Tls13] {
        let (c, s, r) = connect(&asks(PROTOCOL, version), &sc, NOW_MS, None);
        assert_eq!(r, (Ok(()), Ok(())), "nobody asks it for a certificate");
        assert_eq!((c.alpn_protocol(), s.alpn_protocol()), (Some(PROTOCOL), Some(PROTOCOL)));
        assert_eq!(c.peer_certificates()[0].subject.to_rfc4514(), "CN=proof");
        let (_, _, r) = connect(&asks(b"h2", version), &sc, NOW_MS, None);
        assert!(r.1.is_err(), "the others need one");
        let without = ServerConfig { proofs: Vec::new(), ..sc.clone() };
        let (_, _, r) = connect(&asks(PROTOCOL, version), &without, NOW_MS, None);
        assert_eq!(r.1, Err(Error::Local(Alert::NoApplicationProtocol)));
    }
}
