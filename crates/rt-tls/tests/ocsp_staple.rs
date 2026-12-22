//! OCSP stapling: a server staples its response for a client that asks, in TLS 1.3 (with the leaf's
//! certificate entry) and in TLS 1.2 (`CertificateStatus`), and the client checks it and refuses a
//! revoked certificate or an answer that does not check. A certificate that is must-staple (RFC 7633) and a client that
//! requires the check take nothing but a response that says good.

use std::sync::Arc;

use rt_crypto::ec::NamedCurve;
use rt_tls::{
    Alert, CertifiedKey, ClientConfig, Connection, ENTROPY_LEN, Error, OcspPolicy, ServerConfig,
    SniIdentity, Ticket, Trust, Version,
};
use rt_x509::der;
use rt_x509::ext::{Extension, GeneralName};
use rt_x509::generate::{self, CertificateParams};
use rt_x509::ocsp::{CertId, check};
use rt_x509::{Certificate, Name, PrivateKey, oid, time};

const NOW_MS: i64 = 1_800_000_000_000;
const NOW: i64 = NOW_MS / 1000;
const HOST: &str = "ocsp.test";

struct Pki {
    ca: Certificate,
    ca_key: PrivateKey,
    leaf: CertifiedKey,
}

fn pki() -> Pki {
    pki_with(Vec::new())
}

/// The TLS feature extension with `status_request`.
fn must_staple() -> Vec<Extension> {
    let value = der::sequence(&[&der::small_integer(5)]);
    vec![Extension { oid: oid::TLS_FEATURE.to_vec(), critical: false, value }]
}

fn pki_with(extra: Vec<Extension>) -> Pki {
    let ca_key = PrivateKey::generate_ec(NamedCurve::P256, &[1; 40]).expect("generate_ec succeeds");
    let mut p = CertificateParams::node(
        [1; 16],
        Name::build(&[(oid::COMMON_NAME, "CA")]),
        NOW - 60,
        NOW + 86_400,
    );
    p.ca = Some(None);
    p.ext_key_usage.clear();
    let ca = generate::self_signed(&p, &ca_key).expect("self_signed succeeds");
    let key = PrivateKey::generate_ec(NamedCurve::P256, &[2; 40]).expect("generate_ec succeeds");
    let mut lp = CertificateParams::node(
        [2; 16],
        Name::build(&[(oid::COMMON_NAME, HOST)]),
        NOW - 60,
        NOW + 86_400,
    );
    lp.alt_names = vec![GeneralName::Dns(HOST.into())];
    lp.extra = extra;
    let cert = generate::issue(&lp, &key.public_key(), &ca, &ca_key).expect("issue succeeds");
    Pki { ca, ca_key, leaf: CertifiedKey::new(vec![cert], key) }
}

/// The status of a `SingleResponse`.
#[derive(Clone, Copy)]
enum Said {
    Good,
    Revoked,
    Unknown,
}

/// An OCSP response for the leaf, signed by the CA (RFC 6960, 4.2.1).
fn response(p: &Pki, said: Said, next_update: Option<i64>, signer: &PrivateKey) -> Vec<u8> {
    let id = CertId::new(&p.leaf.chain[0], &p.ca).expect("new succeeds");
    let alg = der::sequence(&[&der::object_id(oid::SHA1), &der::null()]);
    let cert_id = der::sequence(&[
        &alg,
        &der::octets(&id.issuer_name_hash),
        &der::octets(&id.issuer_key_hash),
        &der::unsigned_integer(&id.serial),
    ]);
    let status = match said {
        Said::Good => der::tlv(0x80, &[]),
        Said::Unknown => der::tlv(0x82, &[]),
        Said::Revoked => der::constructed(0xa1, &[&time::encode(NOW - 100)]),
    };
    let this = time::encode(NOW - 60);
    let mut single = vec![cert_id, status, this];
    if let Some(n) = next_update {
        single.push(der::constructed(0xa0, &[&time::encode(n)]));
    }
    let refs: Vec<&[u8]> = single.iter().map(Vec::as_slice).collect();
    let responses = der::sequence(&[&der::sequence(&refs)]);
    let responder = der::constructed(0xa1, &[p.ca.subject.der()]);
    let tbs = der::sequence(&[&responder, &time::encode(NOW - 60), &responses]);
    let sig = signer.sign(&tbs).expect("sign succeeds");
    let basic = der::sequence(&[&tbs, &signer.default_algorithm().to_der(), &der::bits(&sig)]);
    let bytes = der::sequence(&[&der::object_id(rt_x509::ocsp::OCSP_BASIC), &der::octets(&basic)]);
    der::sequence(&[&der::tlv(0x0a, &[0]), &der::constructed(0xa0, &[&bytes])])
}

fn pump(c: &mut Connection, s: &mut Connection) -> (Result<(), Error>, Result<(), Error>) {
    let (mut rc, mut rs) = (Ok(()), Ok(()));
    for _ in 0..20 {
        let a = c.take_output();
        let b = s.take_output();
        if a.is_empty() && b.is_empty() {
            break;
        }
        if !a.is_empty() && rs.is_ok() {
            rs = s.feed(&a);
        }
        if !b.is_empty() && rc.is_ok() {
            rc = c.feed(&b);
        }
    }
    (rc, rs)
}

type Ends = (Result<(), Error>, Result<(), Error>);

/// A connection at `now_ms`: how it ended, the client and whether it resumed.
fn open(
    cc: &ClientConfig,
    sc: &ServerConfig,
    now_ms: i64,
    t: Option<Ticket>,
) -> (Ends, Connection) {
    let mut c = Connection::client(Arc::new(cc.clone()), Some(HOST), now_ms, &[3; ENTROPY_LEN], t)
        .expect("client succeeds");
    let mut s = Connection::server(Arc::new(sc.clone()), now_ms, &[4; ENTROPY_LEN]);
    (pump(&mut c, &mut s), c)
}

fn connect(cc: &ClientConfig, sc: &ServerConfig) -> Ends {
    open(cc, sc, NOW_MS, None).0
}

const DONE: Ends = (Ok(()), Ok(()));
const VERSIONS: [Version; 2] = [Version::Tls13, Version::Tls12];

fn client(p: &Pki, v: Version, ocsp: OcspPolicy) -> ClientConfig {
    ClientConfig {
        min_version: Version::Tls12,
        max_version: v,
        ocsp,
        ..ClientConfig::new(Trust::anchors(vec![p.ca.clone()]))
    }
}

fn server(p: &Pki, staple: Option<&[u8]>) -> ServerConfig {
    let identity = CertifiedKey { ocsp: staple.map(<[u8]>::to_vec), ..p.leaf.clone() };
    ServerConfig { min_version: Version::Tls12, ..ServerConfig::new(identity) }
}

#[test]
fn a_stapled_response_is_sent_and_checked_in_tls_1_3_and_1_2() {
    let p = pki();
    let good = response(&p, Said::Good, Some(NOW + 3600), &p.ca_key);
    let id = CertId::new(&p.leaf.chain[0], &p.ca).expect("new succeeds");
    assert!(check(&good, &id, &p.ca, NOW).is_ok());
    let unknown = response(&p, Said::Unknown, Some(NOW + 3600), &p.ca_key);
    let revoked = response(&p, Said::Revoked, Some(NOW + 3600), &p.ca_key);
    let stranger =
        PrivateKey::generate_ec(NamedCurve::P256, &[9; 40]).expect("generate_ec succeeds");
    let forged = response(&p, Said::Good, Some(NOW + 3600), &stranger);
    let expired = response(&p, Said::Good, Some(NOW - 1), &p.ca_key);
    for v in VERSIONS {
        let asks = client(&p, v, OcspPolicy::WhenStapled);
        // Without a response that settles the status, the handshake goes on.
        for staple in [Some(&good[..]), Some(&unknown[..]), None] {
            assert_eq!(connect(&asks, &server(&p, staple)), DONE, "{v:?}");
        }
        let r = connect(&asks, &server(&p, Some(&revoked)));
        assert_eq!(r.0, Err(Error::Certificate(rt_x509::Error::Revoked)), "{v:?}");
        for bad in [&forged, &expired] {
            let r = connect(&asks, &server(&p, Some(bad)));
            assert_eq!(r.0, Err(Error::Local(Alert::BadCertificateStatusResponse)), "{v:?}");
        }
        // A client that does not ask gets no staple, whatever it says.
        let quiet = client(&p, v, OcspPolicy::Off);
        assert_eq!(connect(&quiet, &server(&p, Some(&revoked))), DONE, "{v:?}");
    }
}

#[test]
fn only_a_good_response_passes_when_the_client_or_the_certificate_requires_one() {
    for (p, policy) in [
        (pki(), OcspPolicy::Required),
        (pki_with(must_staple()), OcspPolicy::WhenStapled),
        (pki_with(must_staple()), OcspPolicy::Required),
    ] {
        let good = response(&p, Said::Good, Some(NOW + 3600), &p.ca_key);
        let unknown = response(&p, Said::Unknown, Some(NOW + 3600), &p.ca_key);
        let revoked = response(&p, Said::Revoked, Some(NOW + 3600), &p.ca_key);
        for v in VERSIONS {
            let cc = client(&p, v, policy);
            assert_eq!(connect(&cc, &server(&p, Some(&good))), DONE, "{v:?}");
            for staple in [None, Some(&unknown[..])] {
                let r = connect(&cc, &server(&p, staple));
                assert_eq!(r.0, Err(Error::StapleRequired), "{v:?}");
                assert_eq!(r.1, Err(Error::Peer(Alert::CertificateUnknown)), "{v:?}");
            }
            let r = connect(&cc, &server(&p, Some(&revoked)));
            assert_eq!(r.0, Err(Error::Certificate(rt_x509::Error::Revoked)), "{v:?}");
        }
    }
}

#[test]
fn a_client_that_does_not_ask_accepts_a_must_staple_certificate() {
    let p = pki_with(must_staple());
    for v in VERSIONS {
        assert_eq!(connect(&client(&p, v, OcspPolicy::Off), &server(&p, None)), DONE, "{v:?}");
    }
}

#[test]
fn each_name_of_a_server_has_its_own_response() {
    let p = pki_with(must_staple());
    let good = response(&p, Said::Good, Some(NOW + 3600), &p.ca_key);
    for v in VERSIONS {
        let named = server(&p, Some(&good)).identity;
        let sni = vec![SniIdentity { names: vec![HOST.into()], identity: named }];
        // The response of the default identity is for another certificate and must not go.
        let sc = ServerConfig { sni, ..server(&p, Some(b"another certificate's")) };
        assert_eq!(connect(&client(&p, v, OcspPolicy::WhenStapled), &sc), DONE, "{v:?}");
    }
}

/// Whether a session resumes `after` seconds, under `second`, from one opened under `first`.
fn resumes(p: &Pki, first: OcspPolicy, second: OcspPolicy, next: Option<i64>, after: i64) -> bool {
    let good = response(p, Said::Good, next, &p.ca_key);
    let mut sc = server(p, Some(&good));
    sc.ticket_key = Some(rt_tls::keyschedule::Secret(vec![7; 32]));
    let first = client(p, Version::Tls13, first);
    let (ends, mut c) = open(&first, &sc, NOW_MS, None);
    assert_eq!(ends, DONE);
    // The ticket of a resumed session keeps the time of the response.
    let (ends, mut c) = open(&first, &sc, NOW_MS, c.take_tickets().pop());
    assert_eq!((ends, c.is_resumed()), (DONE, true));
    let ticket = c.take_tickets().pop().expect("a ticket");
    let now_ms = NOW_MS + after * 1000;
    open(&client(p, Version::Tls13, second), &sc, now_ms, Some(ticket)).1.is_resumed()
}

#[test]
fn a_session_resumes_only_while_the_response_it_needs_is_current() {
    use OcspPolicy::{Off, Required, WhenStapled};
    let p = pki();
    let next = Some(NOW + 600);
    assert!(resumes(&p, Required, Required, next, 600));
    assert!(!resumes(&p, Required, Required, next, 601));
    // Without nextUpdate the response lasts ten days, more than the ticket.
    assert!(resumes(&p, Required, Required, None, 601));
    // A session opened without the response does not pass for a checked one.
    assert!(!resumes(&p, Off, Required, next, 0));
    assert!(resumes(&p, WhenStapled, WhenStapled, next, 601));
    let p = pki_with(must_staple());
    assert!(!resumes(&p, WhenStapled, WhenStapled, next, 601));
}
