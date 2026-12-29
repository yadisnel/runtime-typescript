//! Who sent a request, with proxies before the server and without them (033 `trustProxy`).

use std::net::IpAddr;

use rt_http_proto::http1::Request;
use rt_std_http::sender::{Client, Proxies};

const PROXY: &str = "10.0.0.1";
const TRUSTED: &str = "10.0.0.0/8, 2001:db8:1::/48,192.0.2.7";

fn ip(text: &str) -> IpAddr {
    text.parse().expect("an address")
}

fn client(peer: &str, headers: &[(&str, &str)]) -> Client {
    let request = headers.iter().fold(Request::new("GET", "/"), |request, (name, value)| request.header(name, value));
    Proxies::read(TRUSTED).client(ip(peer), &request)
}

fn address(peer: &str, headers: &[(&str, &str)]) -> String {
    client(peer, headers).address.to_string()
}

#[test]
fn what_a_client_that_is_no_proxy_says_does_not_count() {
    let said = [("X-Forwarded-For", "1.1.1.1"), ("X-Forwarded-Proto", "https"), ("X-Forwarded-Host", "a.test")];
    for peer in ["11.0.0.1", "192.0.2.8", "2001:db8:2::1"] {
        assert_eq!(client(peer, &said), Client::direct(ip(peer)));
    }
    let request = Request::new("GET", "/").header("X-Forwarded-For", "1.1.1.1");
    assert_eq!(Proxies::default().client(ip(PROXY), &request), Client::direct(ip(PROXY)));
}

#[test]
fn the_client_is_the_last_address_that_is_of_no_trusted_proxy() {
    for (list, expected) in [
        ("1.1.1.1", "1.1.1.1"),
        ("6.6.6.6, 1.1.1.1", "1.1.1.1"),
        ("6.6.6.6, 1.1.1.1, 10.2.3.4", "1.1.1.1"),
        ("1.1.1.1, 192.0.2.7 ,2001:db8:1::5", "1.1.1.1"),
        ("10.0.0.3, 10.0.0.2", "10.0.0.3"),
        ("1.1.1.1:8080", "1.1.1.1"),
        ("[2001:db8::1]:443", "2001:db8::1"),
        ("[2001:db8::1]", "2001:db8::1"),
        ("::ffff:1.1.1.1", "1.1.1.1"),
        ("1.1.1.1, unknown, 10.0.0.2", "10.0.0.2"),
        ("", PROXY),
    ] {
        assert_eq!(address(PROXY, &[("x-forwarded-for", list)]), expected, "{list}");
    }
    assert_eq!(address(PROXY, &[("X-Forwarded-For", "6.6.6.6"), ("X-Forwarded-For", "1.1.1.1")]), "1.1.1.1");
    assert_eq!(address("::ffff:10.0.0.1", &[("X-Forwarded-For", "1.1.1.1")]), "1.1.1.1");
}

#[test]
fn the_header_of_the_standard_says_the_same() {
    for (list, expected) in [
        ("for=1.1.1.1", "1.1.1.1"),
        ("For=\"[2001:db8::1]:47011\";by=10.0.0.1", "2001:db8::1"),
        ("for=6.6.6.6, for=1.1.1.1;proto=http, for=10.0.0.2", "1.1.1.1"),
        ("for=\"a, for=6.6.6.6\"", PROXY),
        ("for=_hidden", PROXY),
        ("proto=https", PROXY),
    ] {
        assert_eq!(address(PROXY, &[("Forwarded", list)]), expected, "{list}");
    }
    let said = "for=1.1.1.1;proto=HTTPS;host=\"a.test:8443\", for=10.0.0.2;proto=http";
    let expected = Client { address: ip("1.1.1.1"), scheme: Some("https"), host: Some("a.test:8443".to_owned()) };
    assert_eq!(client(PROXY, &[("Forwarded", said)]), expected);
}

#[test]
fn two_headers_that_differ_are_not_believed() {
    let both = |new| address(PROXY, &[("X-Forwarded-For", "1.1.1.1"), ("Forwarded", new)]);
    assert_eq!(both("for=6.6.6.6"), PROXY);
    assert_eq!(both("for=1.1.1.1"), "1.1.1.1");
}

#[test]
fn the_nearest_proxy_says_the_scheme_and_the_host() {
    let sent = |scheme, host| client(PROXY, &[("X-Forwarded-Proto", scheme), ("X-Forwarded-Host", host)]);
    let secure = Client { address: ip(PROXY), scheme: Some("https"), host: Some("a.test".to_owned()) };
    assert_eq!(sent("https", "a.test"), secure);
    assert_eq!(sent("http, Https", "b.test, a.test"), secure);
    assert_eq!(sent("ftp", ""), Client::direct(ip(PROXY)));
}

#[test]
fn a_block_has_the_addresses_of_its_bits() {
    let is_trusted = |blocks: &str, peer: &str| {
        let request = Request::new("GET", "/").header("X-Forwarded-For", "1.1.1.1");
        Proxies::read(blocks).client(ip(peer), &request).address == ip("1.1.1.1")
    };
    for (blocks, peer, expected) in [
        ("0.0.0.0/0", "9.9.9.9", true),
        ("0.0.0.0/0", "::1", false),
        ("::/0", "2001:db8::9", true),
        ("9.9.9.8/31", "9.9.9.9", true),
        ("9.9.9.8/32", "9.9.9.9", false),
        ("9.9.9.9/33", "9.9.9.9", false),
        ("nothing", "9.9.9.9", false),
        ("", "9.9.9.9", false),
    ] {
        assert_eq!(is_trusted(blocks, peer), expected, "{peer} in {blocks}");
    }
}
