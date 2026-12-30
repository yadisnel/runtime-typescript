//! The pages that the build made, as a client gets them.

use rt_http_proto::server::Response;
use rt_std_assets::pages::Page;
use rt_std_http::stills::{current, made, replace, write};

const MARK: &str = "m4rk";

fn page(text: &str) -> Page {
    made(&format!("<p>{}</p>", text.repeat(200)), MARK, Vec::new())
}

/// The answer with `page` to a request with `headers`.
fn answer(page: &Page, status: u16, method: &str, headers: &[(&str, &str)]) -> Response {
    let own = vec![("content-type".to_owned(), "text/html".to_owned())];
    let mut response = Response { status, headers: own, body: Vec::new() };
    let headers: Vec<_> = headers.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
    write(page, &mut response, (method, &headers));
    response
}

fn value<'r>(response: &'r Response, name: &str) -> Option<&'r str> {
    response.headers.iter().find(|(own, _)| own == name).map(|(_, value)| value.as_str())
}

#[test]
fn a_client_gets_the_form_that_it_takes() {
    let page = page("a");
    for (accepted, encoding, bytes) in [
        ("", None, Some(&page.plain)),
        ("gzip", Some("gzip"), page.gzip.as_ref()),
        ("gzip, br", Some("br"), page.brotli.as_ref()),
    ] {
        let response = answer(&page, 200, "GET", &[("accept-encoding", accepted)]);
        assert_eq!(value(&response, "content-encoding"), encoding);
        assert_eq!(value(&response, "vary"), Some("accept-encoding"));
        assert_eq!(Some(response.body.as_slice()), bytes.map(|bytes| &bytes[..]));
    }
}

#[test]
fn a_client_that_has_it_gets_no_body() {
    let page = page("a");
    let first = answer(&page, 200, "GET", &[("accept-encoding", "br")]);
    let tag = value(&first, "etag").expect("a tag").to_owned();
    assert!(tag.ends_with("-br\""), "{tag}");
    let headers = [("accept-encoding", "br"), ("if-none-match", tag.as_str())];
    let second = answer(&page, 200, "GET", &headers);
    assert_eq!((second.status, second.body.len()), (304, 0));
    assert_eq!(value(&second, "etag"), Some(tag.as_str()));
    assert_eq!(value(&second, "content-type"), None);
    let other = answer(&self::page("b"), 200, "GET", &headers);
    assert_eq!(other.status, 200);
    // The program has made another answer of the page.
    assert_eq!(answer(&page, 404, "GET", &headers).status, 404);
}

#[test]
fn a_short_page_has_one_form() {
    let response = answer(&made("a", MARK, Vec::new()), 200, "GET", &[("accept-encoding", "br, gzip")]);
    assert_eq!(response.body, b"a");
    assert_eq!((value(&response, "content-encoding"), value(&response, "vary")), (None, None));
}

#[test]
fn a_core_serves_the_last_one_that_it_made() {
    assert_eq!(current("/"), None);
    for text in ["a", "b"] {
        replace("/".to_owned(), page(text));
        assert_eq!(current("/").as_deref(), Some(&page(text)));
    }
    assert_eq!(current("/other"), None);
}
