//! The keeper of the certificate of a site, with the authority of the test and a folder.

use std::sync::Arc;
use std::time::Duration;

use rt_std_net::acme::challenges::{ALPN, Kind, Proof, ROUTE};
use rt_std_net::acme::keeper::{Error, Happened, Keeper, LOOK, Settings};
use rt_std_net::acme::site::Site;
use rt_std_net::acme::store::Folder;
use rt_std_net::acme::{Error as Refusal, Solver};
use rt_std_net::tls;
use rt_x509::ext::{Extension, GeneralName};
use rt_x509::generate::{CertificateParams, issue, self_signed};
use rt_x509::ocsp::{AD_OCSP, AUTHORITY_INFO_ACCESS, CertId, Status, respond};
use rt_x509::pem::{encode, label};
use rt_x509::{Certificate, Name, PrivateKey, der};

use crate::authority::{Authority, Fault, NOW, ROOT, VALIDITY, leaf_of, pool, run};
use crate::stored::{Place, storage_key};

const DAY: i64 = 86_400;
const HTTP: &[u8] = b"h2";
const DOMAIN: &str = "shop.example";
/// `id-pe-tlsfeature`, 1.3.6.1.5.5.7.1.24.
const TLS_FEATURE: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x18];

fn site() -> Arc<Site> {
    Arc::new(Site::new(DOMAIN, vec![Kind::TlsAlpn01, Kind::Http01], vec![HTTP.to_vec()]).expect("a site"))
}

/// A process that keeps its certificate in `place`.
fn process(authority: &Authority, place: &Place) -> (Arc<Site>, Keeper<Authority>) {
    let site = site();
    let settings = Settings {
        directory: format!("{ROOT}directory"),
        email: None,
        external: None,
        domains: vec![DOMAIN.to_owned(), "www.shop.example".to_owned()],
    };
    let folder = Folder::open(&place.0, storage_key('A')).expect("a folder");
    (Arc::clone(&site), Keeper::new(authority.clone(), settings, folder, site))
}

/// A step without a server of OCSP.
fn step(keeper: &mut Keeper<Authority>, now: i64) -> (i64, Vec<Happened>) {
    run(keeper.step(now, async |_, _| Err("no route".to_owned())))
}

fn served(site: &Site) -> Vec<u8> {
    leaf_of(site, HTTP, DOMAIN).expect("a handshake").der().to_vec()
}

#[test]
fn a_site_shows_its_proofs_and_goes_on_with_its_certificate() {
    let site = site();
    let own = served(&site);
    let proof = |kind, domain: &str| {
        let (token, authorization) = ("abc".to_owned(), "abc.def".to_owned());
        Proof { kind, domain: domain.to_owned(), token, authorization }
    };
    let (over_tls, over_http) = (proof(Kind::TlsAlpn01, "a.example"), proof(Kind::Http01, "b.example"));
    assert!(leaf_of(&site, ALPN, "a.example").is_none(), "nobody shows it yet");
    run(site.show(&over_tls)).expect("shown");
    run(site.show(&over_http)).expect("shown");
    let shown = leaf_of(&site, ALPN, "A.example").expect("a proof");
    assert_eq!(shown.subject_alt_names, [GeneralName::Dns("a.example".to_owned())]);
    assert!(leaf_of(&site, ALPN, "b.example").is_none());
    assert_eq!(served(&site), own);
    let path = format!("{ROUTE}abc");
    assert_eq!(site.answer(&path).as_deref(), Some("abc.def"));
    run(site.hide(&over_tls));
    run(site.hide(&over_http));
    assert_eq!((leaf_of(&site, ALPN, "a.example").is_none(), site.answer(&path)), (true, None));
}

#[test]
fn the_first_process_asks_for_the_certificate_and_the_others_read_it() {
    let (authority, place) = (Authority::default(), Place::new());
    let (site, mut first) = process(&authority, &place);
    authority.site.replace(Some(Arc::clone(&site)));
    let own = served(&site);
    let (next, happened) = step(&mut first, NOW);
    assert_eq!(happened, [Happened::Issued(NOW + VALIDITY)]);
    assert!((NOW + 60 * DAY..=NOW + 63 * DAY).contains(&next));
    let issued = served(&site);
    assert_ne!(issued, own);
    let asked = authority.log.borrow().len();
    let (other, mut second) = process(&authority, &place);
    assert_eq!(step(&mut second, NOW).1, [Happened::Loaded(NOW + VALIDITY)]);
    assert_eq!((served(&other), authority.log.borrow().len()), (issued, asked));
}

#[test]
fn a_process_waits_while_another_asks_for_the_certificate() {
    let (authority, place) = (Authority::default(), Place::new());
    let (site, mut keeper) = process(&authority, &place);
    authority.site.replace(Some(site));
    let folder = Folder::open(&place.0, storage_key('A')).expect("a folder");
    let claim = folder.claim().expect("a file").expect("nobody asks");
    assert!(folder.claim().expect("a file").is_none(), "one at a time");
    assert_eq!(step(&mut keeper, NOW), (NOW + LOOK, Vec::new()));
    assert!(authority.log.borrow().is_empty());
    drop(claim);
    assert_eq!(step(&mut keeper, NOW + LOOK).1, [Happened::Issued(NOW + VALIDITY)]);
}

#[test]
fn every_process_shows_the_proofs() {
    let (authority, place) = (Authority::default(), Place::new());
    let (_, mut keeper) = process(&authority, &place);
    let (other, replica) = process(&authority, &place);
    // The authority reaches the process that does not ask.
    authority.site.replace(Some(Arc::clone(&other)));
    authority.replica.replace(Some(replica));
    assert_eq!(step(&mut keeper, NOW).1, [Happened::Issued(NOW + VALIDITY)]);
    let replica = authority.replica.take().expect("the other process");
    run(replica.look()).expect("the folder is read");
    assert!(leaf_of(&other, ALPN, DOMAIN).is_none(), "the proofs went away with the request");
}

#[test]
fn the_proofs_of_http_are_shared_and_a_line_of_another_form_is_none() {
    let (authority, place) = (Authority::default(), Place::new());
    let (site, keeper) = process(&authority, &place);
    let folder = Folder::open(&place.0, storage_key('A')).expect("a folder");
    let text = "http-01 shop.example abc abc.def\nhttp-01 shop.example\ndns-01 shop.example ghi ghi.def\n";
    folder.write("proofs", text.as_bytes(), &mut pool()).expect("written");
    for _ in 0..2 {
        run(keeper.look()).expect("the folder is read");
        assert_eq!(site.answer(&format!("{ROUTE}abc")).as_deref(), Some("abc.def"));
        assert_eq!(site.answer(&format!("{ROUTE}ghi")), None);
    }
}

#[test]
fn a_renewal_changes_the_key_and_keeps_the_account() {
    let (authority, place) = (Authority::default(), Place::new());
    let (site, mut keeper) = process(&authority, &place);
    authority.site.replace(Some(Arc::clone(&site)));
    let (next, _) = step(&mut keeper, NOW);
    let key = || leaf_of(&site, HTTP, DOMAIN).expect("a handshake").public_key;
    let (before, account) = (key(), authority.registered.borrow().clone());
    assert_eq!(step(&mut keeper, next - 1), (next, Vec::new()));
    assert_eq!(step(&mut keeper, next).1, [Happened::Issued(NOW + VALIDITY)]);
    assert_ne!(key(), before);
    assert_eq!(*authority.registered.borrow(), account);
}

#[test]
fn a_failure_is_tried_again_and_leaves_the_certificate() {
    let (authority, place) = (Authority::default(), Place::new());
    let (site, mut keeper) = process(&authority, &place);
    authority.site.replace(Some(Arc::clone(&site)));
    authority.down.set(true);
    let failed = |is_error| {
        let error = Error::Authority(Refusal::Connection("connection refused".to_owned()));
        vec![Happened::Failed { error, is_error }]
    };
    let (next, happened) = step(&mut keeper, NOW);
    assert_eq!(happened, failed(true), "there is no certificate");
    assert!((NOW + 60..=NOW + 66).contains(&next));
    authority.down.set(false);
    let (next, happened) = step(&mut keeper, next);
    assert_eq!(happened, [Happened::Issued(NOW + VALIDITY)]);
    let issued = served(&site);
    authority.down.set(true);
    let (retry, happened) = step(&mut keeper, next);
    assert_eq!(happened, failed(false), "there is time");
    assert!((next + 60..=next + 66).contains(&retry));
    assert_eq!(served(&site), issued);
    authority.down.set(false);
    authority.set(Some(Fault::Busy));
    let (last, _) = step(&mut keeper, retry);
    assert!(last >= retry + i64::try_from(Duration::from_secs(3600).as_secs()).expect("an hour"));
}

/// Stores a certificate with these extensions, whose key is `key`, and gives it with its issuer.
fn store(place: &Place, key: &PrivateKey, extra: Vec<Extension>) -> (Certificate, Certificate) {
    let own = PrivateKey::ed25519(&[1; 32]);
    let params = CertificateParams::node([1; 16], Name::build(&[]), NOW - DAY, NOW + 89 * DAY);
    let issuer = self_signed(&CertificateParams { ca: Some(None), ..params.clone() }, &own).expect("a root");
    let names = [DOMAIN, "www.shop.example"].map(|name| GeneralName::Dns(name.to_owned())).to_vec();
    let params = CertificateParams { alt_names: names, extra, ..params };
    let first = issue(&params, &key.public_key(), &issuer, &own).expect("a certificate");
    let record = [encode(label::PRIVATE_KEY, &key.to_pkcs8()), first.to_pem(), issuer.to_pem()].concat();
    let folder = Folder::open(&place.0, storage_key('A')).expect("a folder");
    folder.write("shop.example.pem", record.as_bytes(), &mut pool()).expect("written");
    (first, issuer)
}

fn extension(oid: &[u8], value: Vec<u8>) -> Extension {
    Extension { oid: oid.to_vec(), critical: false, value }
}

#[test]
fn a_certificate_that_needs_a_response_and_names_nobody_is_an_error_once() {
    let (authority, place) = (Authority::default(), Place::new());
    let needs = extension(TLS_FEATURE, der::sequence(&[&der::small_integer(5)]));
    let (stored, _) = store(&place, &PrivateKey::ed25519(&[2; 32]), vec![needs]);
    let (site, mut keeper) = process(&authority, &place);
    let (next, happened) = step(&mut keeper, NOW);
    let missing = Happened::NotStapled { error: tls::Error::NoResponder, is_error: true };
    assert_eq!(happened, [Happened::Loaded(NOW + 89 * DAY), missing]);
    // A client refuses it, as the certificate says, so what the site has is read without one.
    assert_eq!(site.config().identity.chain[0].der(), stored.der());
    assert!(next > NOW + 58 * DAY);
}

/// An extension that names a responder.
fn responder() -> Extension {
    let place = der::sequence(&[&der::object_id(AD_OCSP), &der::tlv(0x86, b"http://ocsp.example")]);
    extension(AUTHORITY_INFO_ACCESS, der::sequence(&[&place]))
}

#[test]
fn a_renewal_that_fails_leaves_the_stapled_response() {
    let (authority, place) = (Authority::default(), Place::new());
    let (stored, issuer) = store(&place, &PrivateKey::ed25519(&[2; 32]), vec![responder()]);
    let id = CertId::new(&stored, &issuer).expect("an id");
    let good = respond(&id, Status::Good, NOW - 60, NOW + 80 * DAY, &PrivateKey::ed25519(&[1; 32]));
    let good = good.expect("a response");
    let (site, mut keeper) = process(&authority, &place);
    run(keeper.step(NOW, async |_, _| Ok(good.clone())));
    assert_eq!(site.config().identity.ocsp.as_ref(), Some(&good));
    authority.down.set(true);
    let (_, happened) = step(&mut keeper, NOW + 70 * DAY);
    assert!(matches!(happened[..], [Happened::Failed { .. }, Happened::NotStapled { .. }]), "{happened:?}");
    assert_eq!(site.config().identity.ocsp.as_ref(), Some(&good), "it is still current");
}

#[test]
fn a_response_is_stapled_and_a_revoked_certificate_is_changed() {
    let (authority, place) = (Authority::default(), Place::new());
    let (stored, issuer) = store(&place, &PrivateKey::ed25519(&[2; 32]), vec![responder()]);
    let says = |status| {
        let id = CertId::new(&stored, &issuer).expect("an id");
        respond(&id, status, NOW - 60, NOW + 7 * DAY, &PrivateKey::ed25519(&[1; 32])).expect("a response")
    };
    let (site, mut keeper) = process(&authority, &place);
    authority.site.replace(Some(Arc::clone(&site)));
    let good = says(Status::Good);
    let (next, happened) = run(keeper.step(NOW, async |_, _| Ok(good.clone())));
    assert_eq!((next, happened), (NOW + DAY / 2, vec![Happened::Loaded(NOW + 89 * DAY)]));
    assert_eq!(site.config().identity.ocsp.as_ref(), Some(&good));
    let revoked = says(Status::Revoked(NOW - 30));
    let (due, happened) = run(keeper.step(next, async |_, _| Ok(revoked.clone())));
    let error = tls::Error::Revoked(NOW - 30);
    assert_eq!((due, happened), (next, vec![Happened::NotStapled { error, is_error: true }]));
    assert_eq!(site.config().identity.ocsp, None);
    assert_eq!(step(&mut keeper, due).1, [Happened::Issued(NOW + VALIDITY)]);
    assert_ne!(served(&site), stored.der());
}
