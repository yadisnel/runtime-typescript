//! Where the requests of a client go: the policy of the destinations and the proxies.

use std::net::IpAddr;

use rt_std_http::client::policy::{Block, Blocked, Policy, is_public};
use rt_std_http::client::proxy::{NotAProxy, Proxies, Proxy};

fn ip(text: &str) -> IpAddr {
    text.parse().expect("an address")
}

fn block(text: &str) -> Block {
    text.parse().expect("a block")
}

/// Addresses of this machine, of private networks, of links, of groups and reserved.
const RESERVED: &str = "\
    0.0.0.0 10.0.0.1 100.64.0.1 100.127.255.255 127.0.0.1 127.255.255.255 169.254.169.254 172.16.0.1 \
    172.31.255.255 192.0.0.1 192.0.2.1 192.88.99.1 192.168.1.1 198.18.0.1 198.19.255.255 198.51.100.1 \
    203.0.113.1 224.0.0.1 239.255.255.255 240.0.0.1 255.255.255.255 :: ::1 ::7f00:1 ::ffff:127.0.0.1 \
    ::ffff:169.254.169.254 64:ff9b::10.0.0.1 64:ff9b::a9fe:a9fe 64:ff9b:1::1 100::1 2001::1 2001:db8::1 \
    2002:7f00:1:: 3fff::1 5f00::1 fc00::1 fd00:ec2::254 fe80::1 febf::1 fec0::1 ff02::1";

/// Addresses of the Internet, next to the blocks above.
const PUBLIC: &str = "\
    1.1.1.1 9.255.255.255 100.63.255.255 100.128.0.0 172.15.0.1 172.32.0.1 192.0.1.1 198.17.0.1 198.20.0.1 \
    223.255.255.255 ::ffff:8.8.8.8 64:ff9b::8.8.8.8 2001:4860:4860::8888 2606:4700::1111 2a00::1";

#[test]
fn only_the_addresses_of_the_internet_are_public() {
    for text in RESERVED.split(' ') {
        assert!(!is_public(ip(text)), "{text}");
        assert_eq!(Policy::default().check_address(ip(text)), Err(Blocked::Address(ip(text))));
    }
    for text in PUBLIC.split(' ') {
        assert!(is_public(ip(text)), "{text}");
        assert_eq!(Policy::strict().check_address(ip(text)), Ok(()));
    }
}

#[test]
fn a_block_has_an_address_in_every_form_of_it() {
    let has = |written: &str, text: &str| block(written).has(ip(text));
    for text in ["10.0.0.1", "::ffff:10.0.0.1", "64:ff9b::10.0.0.1"] {
        assert!(has("10.0.0.0/8", text), "{text}");
        assert!(!has("11.0.0.0/8", text), "{text}");
    }
    assert!(has("64:ff9b::/96", "64:ff9b::8.8.8.8"));
    assert!(has("::ffff:0:0/96", "::ffff:8.8.8.8"));
    assert!(!has("10.0.0.0/8", "64:ff9b:1::10.0.0.1"));
    for text in ["10.0.0.1", "::ffff:10.0.0.1", "64:ff9b::10.0.0.1"] {
        assert!(!has("::/0", text), "{text}");
    }
    let metadata = Policy { allow_private: true, deny: vec![block("169.254.169.254")], ..Policy::default() };
    assert!(metadata.check_target(false, "[64:ff9b::a9fe:a9fe]", None).is_err());
    assert_eq!(metadata.check_target(false, "[64:ff9b::a9fe:a9ff]", None), Ok(()));
}

#[test]
fn a_policy_opens_and_closes_blocks() {
    let policy = Policy {
        allow: vec![block("10.0.0.0/8")],
        deny: vec![block("10.1.0.0/16"), block("8.8.8.8")],
        ..Policy::default()
    };
    assert_eq!(policy.check_address(ip("10.2.0.1")), Ok(()));
    assert_eq!(policy.check_address(ip("::ffff:10.2.0.1")), Ok(()));
    for text in ["10.1.0.1", "8.8.8.8", "192.168.0.1"] {
        assert!(policy.check_address(ip(text)).is_err(), "{text}");
    }
    let all = Policy { allow_private: true, deny: vec![block("fd00::/8")], ..Policy::default() };
    assert_eq!(all.check_address(ip("127.0.0.1")), Ok(()));
    assert!(all.check_address(ip("fd00:ec2::254")).is_err());
}

#[test]
fn blocks_are_read_and_have_their_addresses() {
    assert!(block("0.0.0.0/0").has(ip("9.9.9.9")) && block("::/0").has(ip("2a00::1")));
    assert!(!block("0.0.0.0/0").has(ip("2a00::1")) && !block("::/0").has(ip("9.9.9.9")));
    assert!(block("1.2.3.4").has(ip("1.2.3.4")) && !block("1.2.3.4/32").has(ip("1.2.3.5")));
    for text in ["", "a", "1.2.3.4/33", "1.2.3.4/", "1.2.3.4/-1", "::1/129", "1.2.3/8"] {
        assert!(text.parse::<Block>().is_err(), "{text}");
    }
}

#[test]
fn the_target_is_checked_before_its_name_is_looked_up() {
    let policy = Policy::default();
    assert_eq!(policy.check_target(false, "example.com", Some("other.com")), Ok(()));
    assert_eq!(policy.check_target(true, "[::1]", None), Err(Blocked::Address(ip("::1"))));
    assert_eq!(policy.check_target(true, "169.254.169.254", None), Err(Blocked::Address(ip("169.254.169.254"))));
    let strict = Policy::strict();
    assert_eq!(strict.check_target(true, "example.com", Some("EXAMPLE.com")), Ok(()));
    assert_eq!(strict.check_target(false, "example.com", None), Err(Blocked::Scheme));
    assert_eq!(strict.check_target(true, "www.example.com", Some("example.com")), Err(Blocked::Redirect));
}

fn proxy(host: &str, port: u16) -> Proxy {
    Proxy { host: host.to_owned(), port, is_tls: false, authorization: None }
}

#[test]
fn the_url_of_a_proxy_is_read() {
    assert_eq!(Proxy::parse("http://proxy:3128"), Ok(proxy("proxy", 3128)));
    assert_eq!(Proxy::parse("proxy"), Ok(proxy("proxy", 80)));
    assert_eq!(Proxy::parse("HTTP://[::1]:8080/"), Ok(proxy("::1", 8080)));
    let secure = Proxy::parse("https://Aladdin:open%20sesame@proxy").expect("a proxy");
    assert_eq!((secure.port, secure.is_tls), (443, true));
    assert_eq!(secure.authorization.as_deref(), Some("Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ=="));
    for text in [
        "",
        "socks5://proxy",
        "http://",
        "http://proxy:0",
        "http://proxy:x",
        "http://proxy/path",
        "http://%4@proxy",
        "http://[proxy]",
    ] {
        assert_eq!(Proxy::parse(text), Err(NotAProxy), "{text}");
    }
}

#[test]
fn the_environment_says_the_proxy_of_each_request() {
    let read = |name: &str| {
        let value = match name {
            "http_proxy" => "plain:1",
            "HTTP_PROXY" => "never:9",
            "HTTPS_PROXY" => "secure:2",
            "NO_PROXY" => "example.com, .only.test,10.0.0.0/8,with.port:8080,1.2.3.4,!",
            _ => return None,
        };
        Some(value.to_owned())
    };
    let proxies = Proxies::from_environment(read).expect("right proxies");
    let through = |is_tls, host, port| proxies.of(is_tls, host, port).map(|proxy| proxy.port);
    assert_eq!((through(false, "a.test", 80), through(true, "a.test", 443)), (Some(1), Some(2)));
    for host in [
        "example.com",
        "EXAMPLE.com.",
        "www.example.com",
        "a.only.test",
        "10.1.2.3",
        "1.2.3.4",
        "localhost",
        "127.0.0.2",
        "[::1]",
    ] {
        assert_eq!(through(false, host, 80), None, "{host}");
    }
    for host in ["badexample.com", "only.test", "11.1.2.3", "with.port", "1.2.3.5"] {
        assert_eq!(through(false, host, 80), Some(1), "{host}");
    }
    assert_eq!(through(false, "with.port", 8080), None);
    assert_eq!(Proxies::from_environment(|_| None), Ok(Proxies::default()));
    assert_eq!(
        Proxies::from_environment(|name| (name == "http_proxy").then(|| "socks5://a".to_owned())),
        Err(NotAProxy)
    );
    let all = Proxies::from_environment(|name| Some(if name == "no_proxy" { "*" } else { "p" }.to_owned()));
    assert_eq!(all.expect("right proxies").of(true, "a.test", 443), None);
    assert_eq!(Proxies::only(proxy("p", 3)).of(true, "a.test", 443), Some(&proxy("p", 3)));
}
