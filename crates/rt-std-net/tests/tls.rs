//! The OCSP response of the server, with an authority of the test.

use std::cell::RefCell;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use rt_crypto::ec::NamedCurve;
use rt_std_net::tls::{Error, Stapler};
use rt_x509::ext::Extension;
use rt_x509::generate::{CertificateParams, issue, self_signed};
use rt_x509::ocsp::{AD_OCSP, AUTHORITY_INFO_ACCESS, CertId, Status, respond};
use rt_x509::{Certificate, Name, PrivateKey, der};

const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
/// `id-pe-tlsfeature`, 1.3.6.1.5.5.7.1.24.
const TLS_FEATURE: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x18];

fn key(seed: u8) -> PrivateKey {
    PrivateKey::generate_ec(NamedCurve::P256, &[seed; 40]).expect("a key")
}

/// A certificate with these servers of OCSP, and its issuer.
fn chain(urls: &[&str], must_staple: bool) -> Vec<Certificate> {
    let mut params = CertificateParams::node([1; 16], Name::build(&[]), NOW - DAY, NOW + 90 * DAY);
    params.ca = Some(None);
    let issuer = self_signed(&params, &key(1)).expect("a root");
    params.ca = None;
    let method = der::object_id(AD_OCSP);
    let access: Vec<Vec<u8>> =
        urls.iter().map(|url| der::sequence(&[&method, &der::tlv(0x86, url.as_bytes())])).collect();
    let access: Vec<&[u8]> = access.iter().map(Vec::as_slice).collect();
    let extension = |oid: &[u8], value| Extension { oid: oid.to_vec(), critical: false, value };
    if !urls.is_empty() {
        params.extra.push(extension(AUTHORITY_INFO_ACCESS, der::sequence(&access)));
    }
    if must_staple {
        params.extra.push(extension(TLS_FEATURE, der::sequence(&[&der::small_integer(5)])));
    }
    let first = issue(&params, &key(2).public_key(), &issuer, &key(1)).expect("a certificate");
    vec![first, issuer]
}

fn stapler(urls: &[&str], must_staple: bool) -> Stapler {
    Stapler::new(&chain(urls, must_staple)).expect("a chain").expect("a stapler")
}

/// What the authority says from `from` to `to`.
fn says(status: Status, from: i64, to: i64) -> Vec<u8> {
    let chain = chain(&["http://ocsp.example"], false);
    respond(&CertId::new(&chain[0], &chain[1]).expect("an id"), status, from, to, &key(1)).expect("a response")
}

fn good() -> Vec<u8> {
    says(Status::Good, NOW - HOUR, NOW + 7 * DAY)
}

fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("nothing wakes it"),
    }
}

/// Asks at `now`, with a server that gives `response`.
fn ask(stapler: &mut Stapler, now: i64, response: &Result<Vec<u8>, &str>) -> Result<(), Error> {
    run(stapler.refresh(now, async |_, _| response.clone().map_err(str::to_owned)))
}

#[test]
fn a_good_response_is_stapled_until_its_end() {
    let mut stapler = stapler(&["http://ocsp.example"], false);
    assert_eq!(stapler.response(NOW), None);
    let result = ask(&mut stapler, NOW, &Ok(good()));
    assert_eq!(result, Ok(()));
    assert_eq!(stapler.response(NOW), Some(&good()[..]));
    assert_eq!(stapler.response(NOW + 7 * DAY), Some(&good()[..]));
    assert_eq!(stapler.response(NOW + 7 * DAY + 1), None);
    assert_eq!(stapler.next(NOW, &result), NOW + 12 * HOUR);
}

#[test]
fn the_servers_are_asked_in_order_for_the_certificate() {
    let mut stapler =
        stapler(&["ldap://a.example", "http://b.example", "https://c.example", "http://d.example"], false);
    let asked = RefCell::new(Vec::new());
    let send = async |url: &str, body: Vec<u8>| {
        asked.borrow_mut().push((url.to_owned(), body));
        if url.contains("b.example") { Err("no route".to_owned()) } else { Ok(good()) }
    };
    assert_eq!(run(stapler.refresh(NOW, send)), Ok(()));
    let asked = asked.into_inner();
    assert_eq!(
        asked.iter().map(|(url, _)| url.as_str()).collect::<Vec<_>>(),
        ["http://b.example", "https://c.example"]
    );
    let chain = chain(&["http://ocsp.example"], false);
    assert_eq!(rt_x509::ocsp::request_id(&asked[0].1), CertId::new(&chain[0], &chain[1]));
}

#[test]
fn after_a_failure_the_last_response_stays() {
    let mut stapler = stapler(&["http://ocsp.example"], false);
    ask(&mut stapler, NOW, &Ok(good())).expect("a response");
    let other =
        respond(&CertId { serial: vec![9], ..id() }, Status::Good, NOW, NOW + DAY, &key(1)).expect("a response");
    let forged = respond(&id(), Status::Good, NOW, NOW + DAY, &key(3)).expect("a response");
    for (response, expected) in [
        (Err("no route"), Error::Connection("no route".into())),
        (Ok(b"<html>".to_vec()), Error::Response(rt_x509::Error::Der)),
        (Ok(other), Error::Response(rt_x509::Error::UnknownIssuer)),
        (Ok(forged), Error::Response(rt_x509::Error::BadSignature)),
        (Ok(says(Status::Good, NOW - 9 * DAY, NOW - DAY)), Error::Response(rt_x509::Error::Expired)),
        (Ok(says(Status::Unknown, NOW, NOW + DAY)), Error::Unknown),
    ] {
        let result = ask(&mut stapler, NOW, &response);
        assert_eq!(result, Err(expected.clone()));
        assert_eq!(stapler.response(NOW), Some(&good()[..]));
        assert_eq!(stapler.next(NOW, &result), NOW + HOUR);
        assert!(!stapler.is_error(&expected));
    }
}

fn id() -> CertId {
    let chain = chain(&["http://ocsp.example"], false);
    CertId::new(&chain[0], &chain[1]).expect("an id")
}

#[test]
fn an_older_response_does_not_replace_a_newer_one() {
    let mut stapler = stapler(&["http://ocsp.example"], false);
    ask(&mut stapler, NOW, &Ok(good())).expect("a response");
    let old = says(Status::Good, NOW - 2 * HOUR, NOW + 8 * DAY);
    ask(&mut stapler, NOW, &Ok(old)).expect("a response");
    assert_eq!(stapler.response(NOW), Some(&good()[..]));
    let new = says(Status::Good, NOW, NOW + DAY);
    ask(&mut stapler, NOW, &Ok(new.clone())).expect("a response");
    assert_eq!(stapler.response(NOW), Some(&new[..]));
}

#[test]
fn a_revoked_certificate_has_no_response_and_is_an_error() {
    let mut stapler = stapler(&["http://a.example", "http://b.example"], false);
    ask(&mut stapler, NOW, &Ok(good())).expect("a response");
    let asked = RefCell::new(0);
    let send = async |_: &str, _: Vec<u8>| {
        *asked.borrow_mut() += 1;
        Ok(says(Status::Revoked(NOW - DAY), NOW, NOW + DAY))
    };
    assert_eq!(run(stapler.refresh(NOW, send)), Err(Error::Revoked(NOW - DAY)));
    assert_eq!((asked.into_inner(), stapler.response(NOW)), (1, None));
    assert!(stapler.is_error(&Error::Revoked(NOW - DAY)));
}

#[test]
fn a_short_response_is_renewed_at_the_half_of_what_is_left() {
    for (left, expected) in [(DAY, 12 * HOUR), (DAY - 2, 12 * HOUR - 1), (2 * HOUR, HOUR), (10, 60)] {
        let mut stapler = stapler(&["http://ocsp.example"], false);
        let result = ask(&mut stapler, NOW, &Ok(says(Status::Good, NOW - HOUR, NOW + left)));
        assert_eq!(result, Ok(()));
        assert_eq!(stapler.next(NOW, &result), NOW + expected, "{left}");
    }
}

#[test]
fn a_certificate_that_needs_a_staple_makes_each_failure_an_error() {
    let needs = stapler(&["http://ocsp.example"], true);
    assert!(needs.is_error(&Error::Unknown));
    assert_eq!(Stapler::new(&chain(&[], true)).unwrap_err(), Error::NoResponder);
    assert_eq!(Stapler::new(&chain(&["http://ocsp.example"], true)[..1]).unwrap_err(), Error::NoResponder);
}

#[test]
fn without_a_server_or_an_issuer_there_is_nothing_to_staple() {
    let chains =
        [Vec::new(), chain(&[], false), chain(&["ldap://a"], false), chain(&["http://a"], false)[..1].to_vec()];
    for chain in chains {
        assert!(Stapler::new(&chain).expect("a chain").is_none());
    }
}

#[test]
fn every_error_has_its_text() {
    for (error, text) in [
        (Error::NoResponder, "the certificate needs an OCSP response and does not say who gives it"),
        (Error::Connection("no route".into()), "the OCSP server was not reached: no route"),
        (Error::Unknown, "the OCSP server does not know the certificate"),
        (Error::Revoked(1), "the certificate is revoked"),
    ] {
        assert_eq!(error.to_string(), text);
    }
    let invalid = Error::Response(rt_x509::Error::BadSignature).to_string();
    assert!(invalid.starts_with("the OCSP response is not valid: "), "{invalid}");
}
