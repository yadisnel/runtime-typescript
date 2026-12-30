//! What `[tls]` says of a server, the certificate of two files, the port of plain HTTP and the status (032 FR-007, FR-012).

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use rt_crypto::ec::NamedCurve;
use rt_http_proto::http1::Request;
use rt_std_http::https::redirect::answer;
use rt_std_http::https::status::{Attempt, FILE, Status};
use rt_std_http::https::{Authority, Files, HTTP_PORT, Https, Source, folder_of};
use rt_std_net::acme::Solver;
use rt_std_net::acme::challenges::{Kind, Proof, ROUTE};
use rt_std_net::acme::site::Site;
use rt_x509::ext::GeneralName;
use rt_x509::generate::{CertificateParams, self_signed};
use rt_x509::pem::{encode, label};
use rt_x509::{Name, PrivateKey};

const DOMAIN: &str = "shop.example";
const ENDS: i64 = 1_900_000_000;

type Given<'a> = &'a [(&'a str, &'a str)];

fn of(given: Given<'_>) -> Result<Option<Https>, String> {
    Https::of(|key| given.iter().find(|(own, _)| *own == key).map(|(_, value)| *value))
}

const AUTO: [(&str, &str); 4] = [
    ("tls.mode", "auto"),
    ("tls.domains", "Shop.example,www.shop.example"),
    ("tls.storage", "dir:/var/lib/app"),
    ("tls.storage_key", "ACME_STORAGE_KEY"),
];

fn with(more: Given<'static>) -> Vec<(&'static str, &'static str)> {
    AUTO.iter().chain(more).copied().collect()
}

/// A folder that ends with the test.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("rt-https-{}-{name}", std::process::id()));
        fs::create_dir_all(&path).expect("a folder");
        Self(path)
    }

    /// The files with a certificate of `domain` and its key, made from `seed`.
    fn pair(&self, domain: &str, seed: u8) -> (PathBuf, PathBuf) {
        let (cert, key) = (self.0.join("cert.pem"), self.0.join("key.pem"));
        let (cert_text, key_text) = pem(domain, seed);
        fs::write(&cert, cert_text).expect("written");
        fs::write(&key, key_text).expect("written");
        (cert, key)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pem(domain: &str, seed: u8) -> (String, String) {
    let key = PrivateKey::generate_ec(NamedCurve::P256, &[seed; 40]).expect("a key");
    let mut params = CertificateParams::node([seed; 16], Name::build(&[]), 0, ENDS);
    params.alt_names = vec![GeneralName::Dns(domain.to_owned())];
    let certificate = self_signed(&params, &key).expect("a certificate");
    (encode(label::CERTIFICATE, certificate.der()), encode(label::PRIVATE_KEY, &key.to_pkcs8()))
}

fn site(kinds: Vec<Kind>) -> Arc<Site> {
    Arc::new(Site::new(DOMAIN, kinds, Vec::new()).expect("a site"))
}

fn request(target: &str, host: Option<&str>) -> Request {
    let headers = host.map(|host| ("Host".to_owned(), host.to_owned())).into_iter().collect();
    Request { headers, ..Request::new("GET", target) }
}

#[test]
fn a_server_without_a_certificate_has_plain_http() {
    for given in [&[][..], &[("tls.mode", "off"), ("tls.cert", "a.pem")], &[("tls.cert", "")]] {
        assert_eq!(of(given), Ok(None), "{given:?}");
    }
}

#[test]
fn the_files_are_enough_and_nothing_redirects_unless_the_project_says_it() {
    let source = Source::Files { cert: "a.pem".into(), key: "b.pem".into() };
    let files = [("tls.cert", "a.pem"), ("tls.key", "b.pem")];
    assert_eq!(of(&files), Ok(Some(Https { source: source.clone(), http_port: None })));
    let redirects = [files[0], files[1], ("tls.mode", "files"), ("tls.http_port", "8080")];
    assert_eq!(of(&redirects), Ok(Some(Https { source, http_port: Some(8080) })));
}

#[test]
fn an_authority_has_the_usual_values_of_the_contract() {
    let expected = Authority {
        directory: "https://acme-v02.api.letsencrypt.org/directory".to_owned(),
        email: None,
        account: None,
        domains: vec![DOMAIN.to_owned(), "www.shop.example".to_owned()],
        roots: None,
        storage: "/var/lib/app".into(),
        storage_key: "ACME_STORAGE_KEY".to_owned(),
    };
    let https = |source| Https { source: Source::Authority(Box::new(source)), http_port: Some(HTTP_PORT) };
    assert_eq!(of(&AUTO), Ok(Some(https(expected.clone()))));
    let given = with(&[
        ("tls.ca", "https://ca.example/dir"),
        ("tls.ca_roots", "ca.pem"),
        ("tls.email", "ops@shop.example"),
        ("tls.ca_account", "id"),
        ("tls.ca_account_key", "CA_KEY"),
        ("tls.http_port", "0"),
    ]);
    let other = Authority {
        directory: "https://ca.example/dir".to_owned(),
        email: Some("ops@shop.example".to_owned()),
        account: Some(("id".to_owned(), "CA_KEY".to_owned())),
        roots: Some("ca.pem".into()),
        ..expected
    };
    assert_eq!(of(&given), Ok(Some(Https { http_port: None, ..https(other) })));
}

#[test]
fn what_is_missing_or_wrong_has_its_name() {
    let missing = |key: &str, mode: &str| format!("`{key}` is missing: `tls.mode = \"{mode}\"` needs it");
    assert_eq!(of(&[("tls.cert", "a.pem")]), Err(missing("tls.key", "files")));
    assert_eq!(of(&[("tls.mode", "files")]), Err(missing("tls.cert", "files")));
    for key in ["tls.domains", "tls.storage", "tls.storage_key"] {
        let given: Vec<_> = AUTO.into_iter().filter(|(own, _)| *own != key).collect();
        assert_eq!(of(&given), Err(missing(key, "auto")));
    }
    assert_eq!(of(&with(&[("tls.ca_account", "id")])), Err(missing("tls.ca_account_key", "auto")));
    let wrong = of(&with(&[("tls.ca", "http://ca.example")])).expect_err("no TLS");
    assert!(wrong.contains("`letsencrypt`") && wrong.contains("`http://ca.example`"), "{wrong}");
    assert!(folder_of("bucket").is_err() && folder_of("dir:").is_err());
}

#[test]
fn a_new_pair_of_files_is_served_and_a_wrong_one_leaves_the_one_before() {
    let place = Place::new("files");
    let (cert, key) = place.pair(DOMAIN, 1);
    let site = site(Vec::new());
    assert!(site.certificate().is_none(), "the one that the site signs is of nobody");
    let files = Files::open(&cert, &key, Arc::clone(&site)).expect("a certificate");
    let served = || site.certificate().expect("a certificate").der().to_vec();
    let first = served();
    place.pair(DOMAIN, 2);
    files.serve(&files.read().expect("the files")).expect("a new one");
    let second = served();
    assert_ne!(first, second);
    fs::write(&key, pem(DOMAIN, 3).1).expect("written");
    let error = files.serve(&files.read().expect("the files")).expect_err("the key of another");
    assert!(error.contains("`key` is not the key of the first certificate"), "{error}");
    fs::remove_file(&cert).expect("removed");
    assert!(files.read().expect_err("no file").contains("cert.pem"));
    assert_eq!(served(), second);
}

#[test]
fn a_server_opens_with_its_files_and_says_which_one_is_missing() {
    let place = Place::new("open");
    let (cert, key) = place.pair(DOMAIN, 1);
    let https = |cert, key| Https { source: Source::Files { cert, key }, http_port: Some(8080) };
    let served = https(cert, key.clone()).open().expect("a server");
    assert_eq!(served.http_port, Some(8080));
    assert_eq!(served.site.certificate().expect("a certificate").not_after, ENDS);
    assert!(https(place.0.join("none.pem"), key).open().expect_err("no file").contains("none.pem"));
}

#[test]
fn plain_http_leads_to_the_same_page_over_tls() {
    let site = site(Vec::new());
    let place = |target, host, port| {
        let answer = answer(&request(target, Some(host)), &site, port);
        assert_eq!((answer.status, answer.body.len()), (308, 0));
        answer.headers.into_iter().find(|(name, _)| name == "Location").expect("a place").1
    };
    assert_eq!(place("/a?b=1", DOMAIN, 443), "https://shop.example/a?b=1");
    // Port 80 of the machine is another one of the container, and so is 443.
    assert_eq!(place("/a", DOMAIN, 8443), "https://shop.example/a");
    assert_eq!(place("/a", "shop.example:8080", 8443), "https://shop.example:8443/a");
    assert_eq!(place("/", "shop.example:80", 443), "https://shop.example/");
    assert_eq!(place("/", "[::1]", 8443), "https://[::1]/");
    assert_eq!(place("/", "[::1]:8080", 8443), "https://[::1]:8443/");
    assert_eq!(place("*", DOMAIN, 443), "https://shop.example/");
    assert_eq!(answer(&request("/", None), &site, 443).status, 400);
}

#[test]
fn plain_http_shows_the_proofs_of_the_domains() {
    let site = site(vec![Kind::Http01]);
    let (token, authorization) = ("abc".to_owned(), "abc.def".to_owned());
    // The proof is shown at once.
    drop(site.show(&Proof { kind: Kind::Http01, domain: DOMAIN.to_owned(), token, authorization }));
    let shown = answer(&request(&format!("{ROUTE}abc"), None), &site, 443);
    assert_eq!((shown.status, shown.body.as_slice()), (200, &b"abc.def"[..]));
    assert_eq!(answer(&request(&format!("{ROUTE}other"), Some(DOMAIN)), &site, 443).status, 404);
}

#[test]
fn the_status_is_read_as_it_was_written() {
    let place = Place::new("status");
    let (cert, key) = place.pair(DOMAIN, 1);
    let site = site(Vec::new());
    Files::open(&cert, &key, Arc::clone(&site)).expect("a certificate");
    let failed = Attempt { at: 7, error: Some("the authority is \"down\"".to_owned()) };
    let waiting = Status { domains: vec![DOMAIN.to_owned()], attempt: Some(failed), ..Status::default() };
    let certified = Status::default().with(&site.certificate().expect("a certificate"));
    assert_eq!((certified.ends, &*certified.domains), (Some(ENDS), &[DOMAIN.to_owned()][..]));
    let renewed = Status { attempt: Some(Attempt { at: 8, error: None }), ..certified };
    for status in [waiting, renewed] {
        status.write(&place.0).expect("written");
        let text = fs::read(place.0.join(FILE)).expect("a file");
        assert_eq!(Status::read(&text), Some(status));
    }
    assert_eq!(Status::read(b"{"), None);
    assert!(Status::default().write(&place.0.join("none")).is_err());
}
