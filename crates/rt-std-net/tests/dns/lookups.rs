//! The resolver against a DNS server.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use rt_std_net::dns::config::{Config, Hosts};
use rt_std_net::dns::message::{Data, Type};
use rt_std_net::dns::name::Name;
use rt_std_net::dns::{Answer, Error, Family, Resolver};

use crate::blocking::{Blocking, run};
use crate::server::{Reaction, Server, address, alias, pointer, text};

const HOSTS: &str = "10.0.0.1 web.example\nfe80::9 both\n10.0.0.9 both\n";

fn config(servers: &[SocketAddr]) -> Config {
    Config { servers: servers.into(), timeout: Duration::from_millis(100), ..Config::default() }
}

fn resolver(transport: &Blocking, config: Config) -> Resolver<&Blocking> {
    Resolver::new(transport, config, Hosts::parse(HOSTS))
}

fn lookup(resolver: &Resolver<&Blocking>, host: &str) -> Result<Vec<String>, Error> {
    run(resolver.lookup(host, None)).map(|found| found.iter().map(IpAddr::to_string).collect())
}

fn answer(records: &[Vec<u8>]) -> Reaction {
    Reaction::Answer(0, records.into())
}

fn all(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

#[test]
fn what_the_machine_knows_does_not_reach_a_server() {
    let (server, transport) = (Server::start(), Blocking::default());
    let resolver = resolver(&transport, config(&[server.place]));
    assert_eq!(lookup(&resolver, "192.0.2.7"), Ok(all(&["192.0.2.7"])));
    assert_eq!(lookup(&resolver, "::1"), Ok(all(&["::1"])));
    assert_eq!(lookup(&resolver, "WEB.example"), Ok(all(&["10.0.0.1"])));
    assert_eq!(lookup(&resolver, "both"), Ok(all(&["10.0.0.9", "fe80::9"])));
    assert_eq!(lookup(&resolver, "localhost"), Ok(all(&["127.0.0.1", "::1"])));
    assert_eq!(lookup(&resolver, "db.localhost."), Ok(all(&["127.0.0.1", "::1"])));
    let v6 = |host| run(resolver.lookup(host, Some(Family::V6)));
    assert_eq!(v6("both"), Ok(vec!["fe80::9".parse().expect("an address")]));
    for host in ["web.example", "192.0.2.7", "", "a..b", "ñ.example"] {
        assert_eq!(v6(host), Err(Error::NotFound(host.into())));
    }
    assert!(server.asked().is_empty());
}

#[test]
fn a_name_gives_both_families_and_is_kept() {
    let (server, transport) = (Server::start(), Blocking::default());
    server.on("a.example", 1, answer(&[address("a.example", 30, "192.0.2.1"), address("a.example", 10, "192.0.2.2")]));
    server.on("a.example", 28, answer(&[address("a.example", 60, "2001:db8::1")]));
    let resolver = resolver(&transport, config(&[server.place]));
    for _ in 0..2 {
        assert_eq!(lookup(&resolver, "a.example"), Ok(all(&["192.0.2.1", "192.0.2.2", "2001:db8::1"])));
    }
    assert_eq!(server.asked(), ["udp a.example 1", "udp a.example 28"], "the second comes from the cache");
    for (passed, left) in [(1, 10), (4_000, 6), (4_001, 6)] {
        transport.0.set(Duration::from_millis(passed));
        let found = run(resolver.resolve("a.example", Type::A)).map(|answer| answer.ttl);
        assert_eq!(found, Ok(left), "the shortest, less the whole seconds that have passed");
    }
    transport.0.set(Duration::from_secs(11));
    assert!(lookup(&resolver, "a.example").is_ok());
    assert_eq!(server.asked(), ["udp a.example 1"], "only one of them has ended");
}

#[test]
fn an_absence_is_kept_too() {
    let (server, transport) = (Server::start(), Blocking::default());
    server.on("none.example", 1, Reaction::Absent(3, 20));
    server.on("none.example", 28, Reaction::Absent(0, 20));
    let resolver = resolver(&transport, config(&[server.place]));
    for (at, queries) in [(0, 2), (19, 0), (21, 2)] {
        transport.0.set(Duration::from_secs(at));
        assert_eq!(lookup(&resolver, "none.example"), Err(Error::NotFound("none.example".into())));
        assert_eq!(server.asked().len(), queries, "after {at} s");
    }
    for _ in 0..2 {
        assert!(run(resolver.resolve("unsaid.example", Type::A)).is_err());
    }
    assert_eq!(server.asked().len(), 2, "without a time it is not kept");
}

#[test]
fn aliases_are_followed_in_one_answer_or_in_many() {
    let (server, transport) = (Server::start(), Blocking::default());
    let last = address("c.example", 90, "192.0.2.3");
    server.on(
        "a.example",
        1,
        answer(&[last.clone(), alias("b.example", "c.example"), alias("a.example", "b.example")]),
    );
    server.on("x.example", 1, answer(&[alias("x.example", "c.example")]));
    server.on("c.example", 1, answer(&[last]));
    server.on("loop.example", 1, answer(&[alias("loop.example", "loop.example")]));
    server.on("one.example", 1, answer(&[alias("one.example", "two.example")]));
    server.on("two.example", 1, answer(&[alias("two.example", "one.example")]));
    let resolver = resolver(&transport, config(&[server.place]));
    let expected = Answer { records: vec![Data::Address("192.0.2.3".parse().expect("an address"))], ttl: 60 };
    assert_eq!(run(resolver.resolve("a.example", Type::A)), Ok(expected.clone()));
    assert_eq!(run(resolver.resolve("x.example", Type::A)), Ok(expected));
    assert_eq!(server.asked(), ["udp a.example 1", "udp x.example 1", "udp c.example 1"]);
    assert_eq!(run(resolver.resolve("loop.example", Type::A)), Err(Error::NotFound("loop.example".into())));
    assert_eq!(run(resolver.resolve("one.example", Type::A)), Err(Error::NoServer("one.example".into())));
    assert_eq!(server.asked().len(), 1 + 8, "a loop between names has a limit");
}

#[test]
fn an_answer_gives_as_many_aliases_as_a_name_may_have() {
    let (server, transport) = (Server::start(), Blocking::default());
    let name = |at: usize| format!("n{at}.example");
    let last = address(&name(9), 90, "192.0.2.3");
    let chain = (0..9).map(|at| alias(&name(at), &name(at + 1))).chain([last.clone()]);
    server.on(&name(0), 1, answer(&chain.collect::<Vec<_>>()));
    server.on(&name(9), 1, answer(&[last]));
    let resolver = resolver(&transport, config(&[server.place]));
    let found = run(resolver.resolve(&name(0), Type::A)).expect("an answer");
    assert_eq!(found.records, [Data::Address("192.0.2.3".parse().expect("an address"))]);
    assert_eq!(server.asked(), ["udp n0.example 1", "udp n9.example 1"], "the rest of a long chain is asked for");
}

#[test]
fn a_long_answer_comes_by_tcp() {
    let (server, transport) = (Server::start(), Blocking::default());
    server.on("long.example", 16, answer(&[text("long.example", 4)]));
    let resolver = resolver(&transport, config(&[server.place]));
    let answer = run(resolver.resolve("long.example", Type::Txt)).expect("an answer");
    assert_eq!(answer.records, [Data::Text(vec![vec![b'x'; 200]; 4])]);
    assert_eq!(server.asked(), ["udp long.example 16", "tcp long.example 16"]);
}

#[test]
fn false_responses_do_not_count() {
    let (server, transport) = (Server::start(), Blocking::default());
    server.on("bank.example", 1, Reaction::Attacked(vec![address("bank.example", 5, "192.0.2.4")]));
    let resolver = resolver(&transport, config(&[server.place]));
    let found = run(resolver.lookup("bank.example", Some(Family::V4)));
    assert_eq!(found, Ok(vec!["192.0.2.4".parse().expect("an address")]));
}

#[test]
fn another_server_answers_when_one_fails() {
    let (bad, good, transport) = (Server::start(), Server::start(), Blocking::default());
    good.on("a.example", 1, answer(&[address("a.example", 0, "192.0.2.5")]));
    let ask = |resolver: &Resolver<&Blocking>| run(resolver.resolve("a.example", Type::A)).map(|answer| answer.ttl);
    for reaction in [Reaction::Silence, Reaction::Answer(2, vec![]), Reaction::Answer(5, vec![])] {
        bad.on("a.example", 1, reaction);
        assert_eq!(ask(&resolver(&transport, config(&[bad.place, good.place]))), Ok(0));
        assert_eq!((bad.asked().len(), good.asked().len()), (1, 1));
        let alone = resolver(&transport, config(&[bad.place]));
        assert_eq!(ask(&alone), Err(Error::NoServer("a.example".into())));
        assert_eq!(bad.asked().len(), 2, "each attempt asks once");
    }
    let rotated = resolver(&transport, Config { rotate: true, ..config(&[good.place, bad.place]) });
    for _ in 0..4 {
        assert_eq!(ask(&rotated), Ok(0));
    }
    assert_eq!((bad.asked().len(), good.asked().len()), (2, 4));
}

#[test]
fn one_family_is_enough() {
    let (server, transport) = (Server::start(), Blocking::default());
    server.on("a.example", 1, answer(&[address("a.example", 5, "192.0.2.6")]));
    server.on("a.example", 28, Reaction::Answer(2, vec![]));
    server.on("b.example", 1, answer(&[]));
    server.on("b.example", 28, Reaction::Answer(2, vec![]));
    let resolver = resolver(&transport, config(&[server.place]));
    assert_eq!(lookup(&resolver, "a.example"), Ok(all(&["192.0.2.6"])));
    assert_eq!(lookup(&resolver, "b.example"), Err(Error::NoServer("b.example".into())));
}

#[test]
fn a_short_name_goes_through_the_search_list() {
    let (server, transport) = (Server::start(), Blocking::default());
    server.on("db.two.example", 1, answer(&[address("db.two.example", 0, "192.0.2.8")]));
    let search = ["one.example", "two.example"].map(|name| Name::parse(name).expect(name)).into();
    let asked = |ndots, host: &str| {
        let resolver = resolver(&transport, Config { search: Vec::clone(&search), ndots, ..config(&[server.place]) });
        let result = run(resolver.lookup(host, Some(Family::V4)));
        (
            result.is_ok(),
            server.asked().iter().map(|query| query.split(' ').nth(1).expect("a name").to_owned()).collect(),
        )
    };
    assert_eq!(asked(1, "db"), (true, all(&["db.one.example", "db.two.example"])));
    assert_eq!(asked(0, "db"), (true, all(&["db", "db.one.example", "db.two.example"])));
    assert_eq!(asked(2, "a.b"), (false, all(&["a.b.one.example", "a.b.two.example", "a.b"])));
    assert_eq!(asked(1, "db."), (false, all(&["db"])));
}

#[test]
fn an_address_has_its_names() {
    let (server, transport) = (Server::start(), Blocking::default());
    let v6 = "1.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.8.b.d.0.1.0.0.2.ip6.arpa";
    server.on("1.2.0.192.in-addr.arpa", 12, answer(&[pointer("1.2.0.192.in-addr.arpa", "a.example")]));
    server.on(v6, 12, answer(&[pointer(v6, "b.example")]));
    let resolver = resolver(&transport, config(&[server.place]));
    let names = |text: &str| run(resolver.reverse(text.parse().expect("an address"))).map(|n| n[0].to_string());
    assert_eq!(names("192.0.2.1"), Ok("a.example".into()));
    assert_eq!(names("2001:db8::1"), Ok("b.example".into()));
    assert_eq!(names("192.0.2.9").map_err(|e| e.code()), Err("ERR_DNS_NOTFOUND"));
}

#[test]
fn a_new_configuration_counts_from_the_next_query() {
    let (server, transport) = (Server::start(), Blocking::default());
    server.on("a.example", 1, answer(&[address("a.example", 0, "192.0.2.1")]));
    let unused = "127.0.0.1:9".parse().expect("an address");
    let resolver = resolver(&transport, config(&[unused]));
    let error = run(resolver.resolve("a.example", Type::A)).expect_err("no server");
    assert_eq!(
        (error.code(), error.to_string().as_str()),
        ("ERR_DNS_NO_SERVER", "no DNS server answered for a.example")
    );
    resolver.configure(config(&[server.place]), Hosts::parse("10.9.9.9 new.example"));
    assert!(run(resolver.resolve("a.example", Type::A)).is_ok());
    assert_eq!(lookup(&resolver, "new.example"), Ok(all(&["10.9.9.9"])));
    let missing = Error::NotFound("b".into());
    assert_eq!(missing.to_string(), "b has no records of this type in the DNS");
}
