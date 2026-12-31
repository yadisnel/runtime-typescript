//! Certificates from the authority of the test.

use std::time::Duration;

use rt_json_core::Value;
use rt_std_net::acme::challenges::Kind;
use rt_std_net::acme::{AccountKey, Client, Error, External, Issued, Solver};
use rt_x509::{Certificate, PrivateKey, verify_hostname};

use crate::authority::{Authority, Fault, NOW, ROOT, Site, VALIDITY, base64url, bytes, pool, run};

const DOMAINS: [&str; 2] = ["shop.example", "www.shop.example"];

fn directory() -> String {
    format!("{ROOT}directory")
}

fn account() -> AccountKey {
    AccountKey::generate(&mut pool()).expect("a key")
}

fn site(authority: &Authority) -> Site {
    Site { authority: authority.clone(), kinds: vec![Kind::TlsAlpn01, Kind::Http01], fails: false }
}

fn client(authority: &Authority) -> Result<Client<Authority>, Error> {
    run(Client::open(authority.clone(), &directory(), account(), Some("ops@shop.example"), None))
}

fn obtain_with(authority: &Authority, server: &impl Solver, domains: &[&str]) -> Result<(Issued, PrivateKey), Error> {
    let key = PrivateKey::generate_ec(rt_crypto::ec::NamedCurve::P256, &[7; 40]).expect("a key");
    let domains: Vec<String> = domains.iter().map(|domain| (*domain).to_owned()).collect();
    run(client(authority)?.obtain(&domains, &key, server)).map(|issued| (issued, key))
}

fn obtain(authority: &Authority) -> Result<(Issued, PrivateKey), Error> {
    obtain_with(authority, &site(authority), &DOMAINS)
}

fn domain(result: Result<(Issued, PrivateKey), Error>) -> (String, String) {
    match result {
        Err(Error::Domain { domain, detail }) => (domain, detail),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_certificate_has_the_domains_and_the_key() {
    let authority = Authority::default();
    let (issued, key) = obtain(&authority).expect("a certificate");
    assert_eq!((issued.not_before, issued.not_after), (NOW, NOW + VALIDITY));
    let chain = Certificate::from_pem_all(&issued.chain).expect("a chain");
    assert_eq!((chain.len(), &chain[0].public_key), (2, &key.public_key()));
    assert!(DOMAINS.iter().all(|domain| verify_hostname(&chain[0], domain).is_ok()));
    // Every proof is hidden after it is used, and the second one waited what the authority asked for.
    assert!(authority.shown.borrow().is_empty());
    assert_eq!(authority.hidden.get(), 2);
    assert_eq!(*authority.slept.borrow(), [1, 2, 7, 7, 1, 2]);
    let registered = authority.registered.borrow().clone().expect("an account");
    assert_eq!(registered.get("termsOfServiceAgreed").and_then(Value::as_bool), Some(true));
    let contact = registered.get("contact").and_then(Value::as_array).expect("a contact");
    assert_eq!(contact[0].as_str(), Some("mailto:ops@shop.example"));
    // One nonce is asked for, and the others come with the responses.
    let heads = authority.log.borrow().iter().filter(|line| line.starts_with("Head")).count();
    assert_eq!(heads, 1);
}

#[test]
fn the_first_kind_of_the_server_that_the_authority_offers_is_shown() {
    for (kinds, expected) in [
        (vec![Kind::Http01], Kind::Http01),
        (vec![Kind::TlsAlpn01, Kind::Http01], Kind::TlsAlpn01),
        (vec![Kind::Http01, Kind::TlsAlpn01], Kind::Http01),
    ] {
        let authority = Authority::default();
        let server = Recorder { site: Site { kinds, ..site(&authority) }, seen: std::cell::Cell::new(None) };
        obtain_with(&authority, &server, &DOMAINS).expect("a certificate");
        assert_eq!(server.seen.get(), Some(expected));
    }
}

/// A server that keeps the kind of the last proof.
struct Recorder {
    site: Site,
    seen: std::cell::Cell<Option<Kind>>,
}

impl Solver for Recorder {
    fn kinds(&self) -> &[Kind] {
        self.site.kinds()
    }

    async fn show(&self, proof: &rt_std_net::acme::challenges::Proof) -> Result<(), String> {
        self.seen.set(Some(proof.kind));
        self.site.show(proof).await
    }

    async fn hide(&self, proof: &rt_std_net::acme::challenges::Proof) {
        self.site.hide(proof).await;
    }
}

#[test]
fn an_authority_that_remembers_the_domains_or_is_quick_needs_fewer_steps() {
    let authority = Authority::with(Fault::Known);
    obtain(&authority).expect("a certificate");
    assert_eq!(authority.hidden.get(), 0, "no proof was needed");
    let authority = Authority::with(Fault::Quick);
    obtain(&authority).expect("a certificate");
    assert_eq!(*authority.slept.borrow(), [1, 2, 7, 7]);
}

#[test]
fn an_old_nonce_is_changed_for_a_new_one_four_times() {
    let authority = Authority::with(Fault::OldNonces(4));
    client(&authority).expect("an account");
    let authority = Authority::with(Fault::OldNonces(5));
    let Err(Error::Refused(problem)) = client(&authority) else { panic!("five old nonces") };
    assert_eq!((problem.status, problem.kind.as_str()), (400, "badNonce"));
    assert_eq!(client(&Authority::with(Fault::NoNonce)).unwrap_err(), Error::Response("lacks a nonce"));
}

#[test]
fn a_refusal_says_why_and_for_how_long() {
    let authority = Authority::with(Fault::Busy);
    let error = obtain(&authority).unwrap_err();
    assert_eq!(error.retry_after(), Some(Duration::from_secs(3600)));
    let text = "the certificate authority refused the request: 429 rateLimited: too many; a.example: slow";
    assert_eq!(error.to_string(), text);
    assert_eq!(authority.log.borrow().iter().filter(|line| *line == "Post new-order").count(), 1);

    let until = obtain(&Authority::with(Fault::BusyUntil)).unwrap_err().retry_after().expect("a date is a time too");
    assert!(until > Duration::from_hours(7000 * 365 * 24));

    let Err(Error::Refused(problem)) = client(&Authority::with(Fault::NoDirectory)) else { panic!("no directory") };
    assert_eq!((problem.status, problem.kind.as_str(), problem.retry_after), (503, "", None));
}

#[test]
fn an_authority_out_of_reach_is_an_error_of_the_connection() {
    let authority = Authority::default();
    authority.down.set(true);
    let error = client(&authority).unwrap_err();
    assert_eq!((error.retry_after(), &error), (None, &Error::Connection("connection refused".to_owned())));
    assert_eq!(error.to_string(), "the certificate authority was not reached: connection refused");
}

#[test]
fn a_domain_that_is_not_validated_has_its_name_in_the_error() {
    let authority = Authority::with(Fault::BadProof);
    let failed = domain(obtain(&authority));
    assert_eq!(failed, ("shop.example".to_owned(), "unauthorized: another answer".to_owned()));
    assert_eq!((authority.hidden.get(), authority.shown.borrow().len()), (1, 0), "the proof is hidden too");

    let failed = domain(obtain(&Authority::with(Fault::Refused)));
    assert_eq!(failed, ("shop.example".to_owned(), "it is deactivated".to_owned()));
    let failed = domain(obtain(&Authority::with(Fault::OtherKinds)));
    assert_eq!(failed.1, "no kind of proof fits both sides");
    let failed = domain(obtain(&Authority::with(Fault::Rejected)));
    assert_eq!(failed, ("shop.example, www.shop.example".to_owned(), "caa: no".to_owned()));
}

#[test]
fn a_server_that_cannot_show_the_proof_does_not_ask_the_authority_to_look() {
    let authority = Authority::default();
    let failed = domain(obtain_with(&authority, &Site { fails: true, ..site(&authority) }, &DOMAINS));
    assert_eq!(failed, ("shop.example".to_owned(), "port 443 is taken".to_owned()));
    assert!(!authority.log.borrow().iter().any(|line| line.contains("challenge")));
}

#[test]
fn a_certificate_for_every_name_under_a_domain_is_refused_here() {
    let authority = Authority::default();
    let failed = domain(obtain_with(&authority, &site(&authority), &["shop.example", "*.shop.example"]));
    assert_eq!(failed.0, "*.shop.example");
    assert!(!authority.log.borrow().iter().any(|line| line.contains("order")));
}

#[test]
fn a_step_that_never_ends_stops_the_wait_after_five_minutes() {
    let authority = Authority::with(Fault::Endless);
    assert_eq!(obtain(&authority).unwrap_err(), Error::TimedOut);
    let slow = Authority::with(Fault::Slow);
    obtain(&slow).expect("a certificate");
    assert_eq!(slow.slept.borrow()[..4], [30; 4], "a wait of an hour is cut");
    let slept = authority.slept.borrow();
    assert_eq!(slept[..6], [1, 2, 4, 8, 16, 30]);
    assert!((270..=300).contains(&slept.iter().sum::<u64>()), "{slept:?}");
}

#[test]
fn a_response_that_does_not_fit_is_an_error() {
    let mismatch = "has a certificate of another key or for other domains";
    for (fault, text) in [
        (Fault::OtherKey, mismatch),
        (Fault::FewerNames, mismatch),
        (Fault::NoCertificate, "is not a certificate in PEM"),
        (Fault::PlainUrl, "lacks a URL of https:"),
        (Fault::PathToken, "lacks a token"),
    ] {
        assert_eq!(obtain(&Authority::with(fault)).unwrap_err(), Error::Response(text), "{fault:?}");
    }
    let plain = Client::open(Authority::default(), "http://ca.example/directory", account(), None, None);
    assert_eq!(run(plain).unwrap_err(), Error::Response("lacks a URL of https:"));
}

#[test]
fn an_authority_of_customers_takes_their_account() {
    let authority = Authority::with(Fault::Customers);
    assert_eq!(client(&authority).unwrap_err(), Error::ExternalAccount);
    let external = External { id: "customer 7".to_owned(), key: vec![5; 32].into() };
    run(Client::open(authority.clone(), &directory(), account(), None, Some(&external))).expect("an account");
    let registered = authority.registered.borrow().clone().expect("an account");
    assert!(registered.get("contact").is_none());
    let binding = registered.get("externalAccountBinding").expect("the account of the customer");
    let part = |name: &str| binding.get(name).and_then(Value::as_str).expect(name).to_owned();
    let input = format!("{}.{}", part("protected"), part("payload"));
    let mac = rt_crypto::HashAlgorithm::Sha256.hmac(&[5; 32], input.as_bytes());
    assert_eq!(part("signature"), base64url(mac.as_ref()));
    let header = String::from_utf8(bytes(&part("protected"))).expect("JSON");
    assert_eq!(header, format!(r#"{{"alg":"HS256","kid":"customer 7","url":"{ROOT}new-account"}}"#));
    let jwk = String::from_utf8(bytes(&part("payload"))).expect("JSON");
    assert!(jwk.starts_with(r#"{"crv":"P-256","kty":"EC","x":""#), "{jwk}");
}
