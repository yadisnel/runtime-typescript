//! `/etc/resolv.conf`, `/etc/hosts` and the text of names.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use rt_std_net::dns::config::{Config, Hosts};
use rt_std_net::dns::name::Name;

fn name(text: &str) -> Name {
    Name::parse(text).expect(text)
}

fn config(text: &str) -> Config {
    Config::parse(text, |zone| (zone == "eth0").then_some(7))
}

#[test]
fn a_configuration_has_all_its_parts() {
    let found = config(
        "# a comment\n; another\nnameserver 10.0.0.1\nnameserver 2001:db8::1\nnameserver fe80::1%eth0\n\
         nameserver 10.0.0.4\ndomain first.example\nsearch svc.cluster.local  cluster.local\n\
         options ndots:5 timeout:2 attempts:3 rotate edns0\n",
    );
    let servers: Vec<SocketAddr> =
        ["10.0.0.1:53", "[2001:db8::1]:53", "[fe80::1%7]:53"].map(|text| text.parse().expect(text)).into();
    let search = ["svc.cluster.local", "cluster.local"].map(name).into();
    let expected = Config { servers, search, ndots: 5, timeout: Duration::from_secs(2), attempts: 3, rotate: true };
    assert_eq!(found, expected);
}

#[test]
fn what_is_not_understood_leaves_the_defaults() {
    assert_eq!(config(""), Config::default());
    let text = "nameserver\nnameserver ten\nnameserver fe80::1%none\nnameserver 1.2.3.4%1\nsearch ..\noptions ndots timeout:x\nsortlist a";
    assert_eq!(config(text), Config::default());
    assert_eq!(config("search a b\ndomain c").search, [name("c")]);
    assert_eq!(config("nameserver fe80::1%3").servers, ["[fe80::1%3]:53".parse::<SocketAddr>().expect("an address")]);
}

#[test]
fn the_options_have_the_limits_of_the_system() {
    let most = config("options ndots:99999999999 timeout:900 attempts:99999999999");
    assert_eq!((most.ndots, most.timeout, most.attempts), (15, Duration::from_secs(30), 5));
    let least = config("options ndots:0 timeout:0 attempts:0");
    assert_eq!((least.ndots, least.timeout, least.attempts), (0, Duration::from_secs(1), 1));
}

#[test]
fn hosts_give_every_address_of_a_name() {
    let hosts = Hosts::parse(
        "127.0.0.1 localhost # the machine\n::1\tlocalhost ip6-localhost\n127.0.0.1 localhost\n#10.0.0.1 no\nbad name\n\n10.0.0.2 Web web.example\n",
    );
    let addresses = |text: &str| hosts.addresses(&name(text)).iter().map(IpAddr::to_string).collect::<Vec<_>>();
    assert_eq!(addresses("LOCALHOST"), ["127.0.0.1", "::1"]);
    assert_eq!(addresses("web"), ["10.0.0.2"]);
    assert_eq!(addresses("web.example."), ["10.0.0.2"]);
    assert!(addresses("no").is_empty() && addresses("name").is_empty());
}

#[test]
fn names_have_the_limits_of_the_dns() {
    let label = "a".repeat(63);
    let longest = format!("{label}.{label}.{label}.{}", &label[..61]);
    assert_eq!(name(&longest).as_bytes().len(), 255);
    assert_eq!(name(&longest).to_string(), longest);
    assert_eq!(name("Example.COM."), name("example.com"));
    assert_eq!((name(".").to_string().as_str(), name(".").as_bytes()), (".", &[0][..]));
    for bad in ["", "..", "a..b", ".a", "a b", "ñ.es", "a\0", &format!("{label}a"), &format!("{longest}a")] {
        assert!(Name::parse(bad).is_none(), "{bad:?}");
    }
}
