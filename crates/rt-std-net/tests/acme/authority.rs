//! A certificate authority that checks every request as RFC 8555 says, and that a test makes fail.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::future::ready;
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use rt_crypto::ec::{NamedCurve, ecdsa_verify};
use rt_crypto::{HashAlgorithm, sha256};
use rt_json_core::{Value, parse};
use rt_std_crypto::random::Pool;
use rt_std_encoding::{Base64, base64};
use rt_std_net::acme::challenges::{ALPN, Kind, Proof};
use rt_std_net::acme::keeper::Keeper;
use rt_std_net::acme::site;
use rt_std_net::acme::{Host, Method, Request, Response, Solver};
use rt_tls::{ClientConfig, Connection, ENTROPY_LEN, Trust, Version};
use rt_x509::csr::CertificateRequest;
use rt_x509::generate::{CertificateParams, issue, self_signed};
use rt_x509::{Certificate, Name, PrivateKey};

pub const ROOT: &str = "https://ca.example/";
/// The start of the validity of the certificates, in seconds.
pub const NOW: i64 = 1_800_000_000;
pub const VALIDITY: i64 = 90 * 86_400;

/// What goes wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// This many requests in a row have an old nonce.
    OldNonces(usize),
    /// No response has a nonce.
    NoNonce,
    /// A new order is refused, with a time to wait.
    Busy,
    /// As [`Fault::Busy`], with a date far away.
    BusyUntil,
    /// The proof is not accepted.
    BadProof,
    /// The authorization was refused before.
    Refused,
    /// No proof is of a kind that the server shows.
    OtherKinds,
    /// The token has characters that a path takes as its own.
    PathToken,
    /// A step never ends.
    Endless,
    /// The order fails when it is finished.
    Rejected,
    /// Each wait is of an hour.
    Slow,
    /// The certificate has another key.
    OtherKey,
    /// The certificate does not have the last domain.
    FewerNames,
    /// The certificate is not one.
    NoCertificate,
    /// The URL of the certificate has no TLS.
    PlainUrl,
    /// The authority remembers the domains.
    Known,
    /// The order is ready as soon as it is finished.
    Quick,
    /// The directory needs the account of a customer.
    Customers,
    /// The directory is not there.
    NoDirectory,
}

pub fn bytes(text: &str) -> Vec<u8> {
    base64::decode(text.as_bytes(), Base64 { url: true, strict: true }).expect("base64url")
}

pub fn base64url(bytes: &[u8]) -> String {
    base64::encode(bytes, true, false).into_iter().map(char::from).collect()
}

fn json(bytes: &[u8]) -> Value {
    parse(bytes).expect("JSON")
}

fn text(value: &Value, name: &str) -> String {
    value.get(name).and_then(Value::as_str).expect(name).to_owned()
}

#[derive(Debug, Default)]
struct State {
    fault: Option<Fault>,
    nonces: BTreeSet<String>,
    count: usize,
    account: Option<Value>,
    order: Vec<String>,
    /// The polls that each authorization or order has left before it settles.
    polls: BTreeMap<String, u32>,
    proved: BTreeSet<usize>,
    chain: Option<String>,
}

/// `id-pe-acmeIdentifier`, 1.3.6.1.5.5.7.1.31.
const ACME_IDENTIFIER: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x1f];

/// The certificate that a site gives to a client that offers a protocol for a name, if they agree.
pub fn leaf_of(site: &site::Site, protocol: &[u8], name: &str) -> Option<Certificate> {
    let trust = Trust { is_unchecked: true, ..Trust::anchors(Vec::new()) };
    let config =
        ClientConfig { alpn: vec![protocol.to_vec()], min_version: Version::Tls12, ..ClientConfig::new(trust) };
    let mut client = Connection::client(Arc::new(config), Some(name), NOW * 1000, &[1; ENTROPY_LEN], None).ok()?;
    let mut server = Connection::server(site.config(), NOW * 1000, &[2; ENTROPY_LEN]);
    while client.is_handshaking() || server.is_handshaking() {
        server.feed(&client.take_output()).ok()?;
        client.feed(&server.take_output()).ok()?;
    }
    client.peer_certificates().first().cloned()
}

/// The authority and the network to it.
#[derive(Clone, Debug, Default)]
pub struct Authority {
    state: Rc<RefCell<State>>,
    pub shown: Rc<RefCell<Vec<Proof>>>,
    pub hidden: Rc<Cell<usize>>,
    pub slept: Rc<RefCell<Vec<u64>>>,
    /// The method and the path of each request.
    pub log: Rc<RefCell<Vec<String>>>,
    /// The payload of the request for an account.
    pub registered: Rc<RefCell<Option<Value>>>,
    pub down: Rc<Cell<bool>>,
    /// The site where it looks for the proofs of `tls-alpn-01`, in place of those of `shown`.
    pub site: Rc<RefCell<Option<Arc<site::Site>>>>,
    /// Another process, which looks at the folder while this one waits.
    pub replica: Rc<RefCell<Option<Keeper<Authority>>>>,
}

fn key(seed: u8) -> PrivateKey {
    PrivateKey::generate_ec(NamedCurve::P256, &[seed; 40]).expect("a key")
}

impl Authority {
    pub fn with(fault: Fault) -> Self {
        let authority = Self::default();
        authority.set(Some(fault));
        authority
    }

    pub fn set(&self, fault: Option<Fault>) {
        self.state.borrow_mut().fault = fault;
    }

    fn fault(&self, fault: Fault) -> bool {
        self.state.borrow().fault == Some(fault)
    }

    fn respond(&self, status: u16, body: &str) -> Response {
        let mut state = self.state.borrow_mut();
        state.count += 1;
        let nonce = format!("nonce-{}", state.count);
        let mut headers = Vec::new();
        if state.fault != Some(Fault::NoNonce) {
            headers.push(("Replay-Nonce".to_owned(), nonce.clone()));
            state.nonces.insert(nonce);
        }
        Response { status, headers, body: body.as_bytes().to_vec() }
    }

    fn located(&self, status: u16, path: &str, body: &str) -> Response {
        let mut response = self.respond(status, body);
        response.headers.push(("location".to_owned(), format!("{ROOT}{path}")));
        response
    }

    /// Checks the signature, the nonce, the URL and the account, and gives the payload.
    fn verify(&self, request: &Request) -> Result<Vec<u8>, Response> {
        let body = json(request.body.as_bytes());
        let (protected, payload) = (text(&body, "protected"), text(&body, "payload"));
        let header = json(&bytes(&protected));
        assert_eq!((text(&header, "alg").as_str(), text(&header, "url")), ("ES256", request.url.clone()));
        let is_new = request.url.ends_with("new-account");
        let jwk = if is_new {
            assert!(header.get("kid").is_none());
            header.get("jwk").expect("a key").clone()
        } else {
            assert!(header.get("jwk").is_none());
            assert_eq!(text(&header, "kid"), format!("{ROOT}account/1"));
            self.state.borrow().account.clone().expect("an account")
        };
        let point = [vec![4], bytes(&text(&jwk, "x")), bytes(&text(&jwk, "y"))].concat();
        let input = format!("{protected}.{payload}");
        let signature = bytes(&text(&body, "signature"));
        assert!(ecdsa_verify(NamedCurve::P256, &point, HashAlgorithm::Sha256, input.as_bytes(), &signature));
        let mut state = self.state.borrow_mut();
        let known = state.nonces.remove(&text(&header, "nonce"));
        assert!(known, "a nonce of the authority, and once");
        if let Some(Fault::OldNonces(left @ 1..)) = &mut state.fault {
            *left -= 1;
            drop(state);
            return Err(self.respond(400, r#"{"type":"urn:ietf:params:acme:error:badNonce","detail":"old"}"#));
        }
        if is_new {
            state.account = Some(jwk);
        }
        Ok(bytes(&payload))
    }

    fn answer(&self, request: &Request) -> Response {
        let path = request.url.strip_prefix(ROOT).expect("a URL of the authority");
        match (request.method, path) {
            (Method::Get, "directory") => return self.directory(),
            (Method::Head, "new-nonce") => return self.respond(200, ""),
            (Method::Post, _) => {}
            _ => panic!("{request:?}"),
        }
        let payload = match self.verify(request) {
            Ok(payload) => payload,
            Err(response) => return response,
        };
        let (kind, number) = path.split_once('/').unwrap_or((path, ""));
        let at = number.parse().unwrap_or(0);
        // Only these take a payload; the others are requests for a document.
        let posts = ["new-account", "new-order", "challenge", "finalize"];
        assert_eq!(payload.is_empty(), !posts.contains(&kind), "{path}");
        match kind {
            "new-account" => {
                *self.registered.borrow_mut() = Some(json(&payload));
                self.located(201, "account/1", "{}")
            }
            "new-order" => self.new_order(&payload),
            "authorization" => self.authorization(at),
            "challenge" => {
                assert_eq!(payload, b"{}");
                self.look(at);
                self.respond(200, "{}")
            }
            "order" => self.order(),
            "finalize" => self.finalize(&payload),
            "certificate" => {
                let chain = self.state.borrow().chain.clone().expect("a certificate");
                self.respond(200, &chain)
            }
            _ => panic!("{path}"),
        }
    }

    fn directory(&self) -> Response {
        if self.fault(Fault::NoDirectory) {
            return self.respond(503, "<html>\u{1}</html>");
        }
        let customers = self.fault(Fault::Customers);
        let body = format!(
            r#"{{"newNonce":"{ROOT}new-nonce","newAccount":"{ROOT}new-account","newOrder":"{ROOT}new-order",
                "meta":{{"externalAccountRequired":{customers}}}}}"#
        );
        Response { status: 200, headers: Vec::new(), body: body.into_bytes() }
    }

    fn new_order(&self, payload: &[u8]) -> Response {
        if self.fault(Fault::Busy) || self.fault(Fault::BusyUntil) {
            let body = r#"{"type":"urn:ietf:params:acme:error:rateLimited","detail":"too\nmany","subproblems":[
                {"type":"x","detail":"slow","identifier":{"type":"dns","value":"a.example"}}]}"#;
            let mut response = self.respond(429, body);
            let until = if self.fault(Fault::Busy) { " 3600 " } else { "Fri, 31 Dec 9999 23:59:59 GMT" };
            response.headers.push(("Retry-After".to_owned(), until.to_owned()));
            return response;
        }
        let payload = json(payload);
        let names = payload.get("identifiers").and_then(Value::as_array).expect("identifiers");
        assert!(names.iter().all(|name| text(name, "type") == "dns"));
        let order = names.iter().map(|name| text(name, "value")).collect();
        let mut state = self.state.borrow_mut();
        *state = State {
            order,
            polls: BTreeMap::new(),
            proved: BTreeSet::new(),
            chain: None,
            ..std::mem::take(&mut *state)
        };
        drop(state);
        self.located(201, "order/1", &self.order_body("pending"))
    }

    fn order_body(&self, status: &str) -> String {
        let count = self.state.borrow().order.len();
        let list: Vec<String> = (0..count).map(|at| format!(r#""{ROOT}authorization/{at}""#)).collect();
        let certificate =
            if self.fault(Fault::PlainUrl) { "http://ca.example/x".to_owned() } else { format!("{ROOT}certificate/1") };
        format!(
            r#"{{"status":"{status}","authorizations":[{}],"finalize":"{ROOT}finalize/1","certificate":"{certificate}"}}"#,
            list.join(",")
        )
    }

    /// Whether `what` has not settled yet. It takes two polls, or never does.
    fn works(&self, what: &str) -> bool {
        let endless = self.fault(Fault::Endless);
        let mut state = self.state.borrow_mut();
        let left = state.polls.entry(what.to_owned()).or_insert(2);
        if endless {
            return true;
        }
        let works = *left > 0;
        *left = left.saturating_sub(1);
        works
    }

    fn token(&self, at: usize) -> String {
        if self.fault(Fault::PathToken) { "../secret".to_owned() } else { format!("Token_-{at}") }
    }

    fn authorization(&self, at: usize) -> Response {
        let domain = self.state.borrow().order[at].clone();
        let known = self.fault(Fault::Known);
        let asked = self.state.borrow().polls.contains_key(&format!("challenge {at}"));
        let status = if known {
            "valid"
        } else if self.fault(Fault::Refused) {
            "deactivated"
        } else if !asked || self.works(&format!("challenge {at}")) {
            "pending"
        } else if self.state.borrow().proved.contains(&at) {
            "valid"
        } else {
            "invalid"
        };
        let error = if status == "invalid" {
            r#","error":{"type":"urn:ietf:params:acme:error:unauthorized","detail":"another answer"}"#
        } else {
            ""
        };
        let kinds: &[&str] =
            if self.fault(Fault::OtherKinds) { &["dns-01"] } else { &["dns-01", "http-01", "tls-alpn-01"] };
        let token = self.token(at);
        let offers: Vec<String> = kinds
            .iter()
            .map(|kind| format!(r#"{{"type":"{kind}","url":"{ROOT}challenge/{at}","token":"{token}"{error}}}"#))
            .collect();
        let body = format!(
            r#"{{"status":"{status}","identifier":{{"type":"dns","value":"{domain}"}},"challenges":[{}]}}"#,
            offers.join(",")
        );
        let mut response = self.respond(200, &body);
        if status == "pending" && self.fault(Fault::Slow) {
            response.headers.push(("Retry-After".to_owned(), "3600".to_owned()));
        } else if status == "pending" && at == 1 {
            response.headers.push(("Retry-After".to_owned(), "7".to_owned()));
        }
        response
    }

    /// Looks for the proof in the server of the domain.
    fn look(&self, at: usize) {
        let mut state = self.state.borrow_mut();
        let jwk = state.account.clone().expect("an account");
        let canonical = format!(r#"{{"crv":"P-256","kty":"EC","x":"{}","y":"{}"}}"#, text(&jwk, "x"), text(&jwk, "y"));
        let expected = format!("Token_-{at}.{}", base64url(&sha256(canonical.as_bytes())));
        let shown = self.shown.borrow();
        let digest = sha256(expected.as_bytes());
        let proves = |leaf: &Certificate| {
            leaf.extension(ACME_IDENTIFIER).is_some_and(|found| found.critical && found.value.ends_with(&digest))
        };
        let of_site = self.site.borrow().as_ref().map(|site| leaf_of(site, ALPN, &state.order[at]));
        let is_proved = of_site.flatten().is_some_and(|leaf| proves(&leaf));
        let found =
            is_proved || shown.iter().any(|proof| proof.domain == state.order[at] && proof.authorization == expected);
        if found && state.fault != Some(Fault::BadProof) {
            state.proved.insert(at);
        }
        state.polls.insert(format!("challenge {at}"), 2);
    }

    fn order(&self) -> Response {
        let finished = self.state.borrow().chain.is_some();
        let ready = self.fault(Fault::Known) || self.state.borrow().proved.len() == self.state.borrow().order.len();
        let status = match (finished, ready) {
            (true, _) if self.works("order") => "processing",
            (true, _) => "valid",
            (_, true) => "ready",
            _ => "pending",
        };
        self.respond(200, &self.order_body(status))
    }

    fn finalize(&self, payload: &[u8]) -> Response {
        let request = CertificateRequest::from_der(&bytes(&text(&json(payload), "csr"))).expect("a signed request");
        if self.fault(Fault::Rejected) {
            return self.respond(200, r#"{"status":"invalid","error":{"type":"caa","detail":"no"}}"#);
        }
        let mut names = request.alt_names.clone();
        let subject = if self.fault(Fault::OtherKey) { key(9).public_key() } else { request.public_key.clone() };
        if self.fault(Fault::FewerNames) {
            names.pop();
        }
        let root = key(1);
        let mut params = CertificateParams::node([1; 16], Name::build(&[]), NOW, NOW + VALIDITY);
        params.ca = Some(None);
        let issuer = self_signed(&params, &root).expect("a root");
        params.ca = None;
        params.alt_names = names;
        let certificate = issue(&params, &subject, &issuer, &root).expect("a certificate");
        let chain = if self.fault(Fault::NoCertificate) {
            "sorry".to_owned()
        } else {
            certificate.to_pem() + &Certificate::to_pem(&issuer)
        };
        self.state.borrow_mut().chain = Some(chain);
        let status = if self.fault(Fault::Quick) { "valid" } else { "processing" };
        self.respond(200, &self.order_body(status))
    }
}

impl Host for Authority {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, String>> {
        self.log.borrow_mut().push(format!("{:?} {}", request.method, request.url.replace(ROOT, "")));
        ready(if self.down.get() { Err("connection refused".to_owned()) } else { Ok(self.answer(&request)) })
    }

    fn sleep(&self, time: Duration) -> impl Future<Output = ()> {
        self.slept.borrow_mut().push(time.as_secs());
        if let Some(replica) = &*self.replica.borrow() {
            run(replica.look()).expect("the folder is read");
        }
        ready(())
    }
}

/// The server of the domains.
pub struct Site {
    pub authority: Authority,
    pub kinds: Vec<Kind>,
    pub fails: bool,
}

impl Solver for Site {
    fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    fn show(&self, proof: &Proof) -> impl Future<Output = Result<(), String>> {
        if self.fails {
            return ready(Err("port 443 is taken".to_owned()));
        }
        self.authority.shown.borrow_mut().push(proof.clone());
        ready(Ok(()))
    }

    async fn hide(&self, proof: &Proof) {
        self.authority.shown.borrow_mut().retain(|shown| shown != proof);
        self.authority.hidden.set(self.authority.hidden.get() + 1);
    }
}

/// Runs a future that never waits for anything outside.
pub fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("nothing wakes it"),
    }
}

pub fn pool() -> Pool {
    Pool::new()
}
