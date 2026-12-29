//! The requests to a certificate authority against servers of this program (032 FR-008, FR-011).

use rt_std_http::authority::Authority;
use rt_std_net::acme::{Host, Method, Request};

use crate::run;
use crate::servers::{self, scripted, secure};

#[test]
fn a_request_of_acme_goes_over_tls_to_the_authority() {
    let certificates = servers::Authority::new();
    let server = secure(&certificates);
    let authority = Authority::new(certificates.pem());
    let url = format!("https://127.0.0.1:{}/new-order?a=b", server.port);
    let ask = |method, body: &str| run(authority.send(Request { method, url: url.clone(), body: body.to_owned() }));
    let answer = ask(Method::Post, "{}").expect("an answer");
    assert_eq!((answer.status, answer.body.as_slice()), (200, b"POST /new-order?a=b {}".as_slice()));
    assert_eq!(ask(Method::Get, "").expect("an answer").body, b"GET /new-order?a=b ");
    let stranger = Authority::new(String::new());
    let error = run(stranger.send(Request { method: Method::Get, url, body: String::new() })).expect_err("no trust");
    assert!(error.contains("ERR_TLS_CERT"), "{error}");
}

#[test]
fn a_request_of_ocsp_has_its_type_and_gives_the_body() {
    let server = scripted(vec![
        vec!["HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nyes"],
        vec!["HTTP/1.1 503 Busy\r\nContent-Length: 0\r\n\r\n"],
        vec!["HTTP/1.1 200 OK\r\nContent-Length: 2000000\r\n\r\n"],
    ]);
    let url = format!("http://127.0.0.1:{}/ocsp", server.port);
    let ask = |url: &str| run(Authority::new(String::new()).ask_ocsp(url, b"who".to_vec()));
    assert_eq!(ask(&url), Ok(b"yes".to_vec()));
    assert_eq!(ask(&url), Err("the server of OCSP answered 503".to_owned()));
    assert!(ask(&url).is_err(), "the answer has no body");
    assert_eq!(ask("ldap://a.example/"), Err("ldap://a.example/ is not a URL of HTTP".to_owned()));
    let seen = server.seen();
    assert!(seen[0].starts_with("POST /ocsp HTTP/1.1\r\n"), "{}", seen[0]);
    assert!(seen[0].contains("\r\nContent-Type: application/ocsp-request\r\n"), "{}", seen[0]);
    assert!(seen[0].ends_with("\r\n\r\nwho"), "{}", seen[0]);
}
