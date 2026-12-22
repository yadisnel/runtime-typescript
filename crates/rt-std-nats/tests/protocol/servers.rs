//! The order of the attempts to connect.

use rt_std_nats::servers::{Server, Servers};

fn server(host: &str, port: u16, is_tls: bool) -> Server {
    Server { host: host.into(), port, is_tls }
}

#[test]
fn a_url_has_a_host_a_port_and_tls() {
    for (url, expected) in [
        ("nats://a.example", Some(server("a.example", 4222, false))),
        ("tls://a.example:1/", Some(server("a.example", 1, true))),
        ("10.0.0.1:4333", Some(server("10.0.0.1", 4333, false))),
        ("[::1]:7", Some(server("::1", 7, false))),
        ("nats://[::1]", Some(server("::1", 4222, false))),
        ("ws://a", None),
        ("nats://", None),
        ("nats://u:p@a", None),
        ("nats://u@a", None),
        ("a:x", None),
        ("a:70000", None),
        ("a/b", None),
        ("[::1", None),
        ("[::1]7", None),
        ("a b", None),
    ] {
        assert_eq!(Server::parse(url), expected, "{url}");
    }
}

fn servers(count: u16) -> Servers {
    Servers::new((0..count).map(|port| server("a", port, true)).collect(), 0)
}

fn ports(servers: &mut Servers, count: usize) -> Vec<u16> {
    (0..count).map(|_| servers.next_server(0).expect("a server").0.port).collect()
}

#[test]
fn each_server_is_tried_once_without_a_wait() {
    let mut servers = servers(3);
    let waits: Vec<(u16, u64)> =
        (0..12).map(|_| servers.next_server(0).map(|(server, wait)| (server.port, wait)).expect("a server")).collect();
    let expected = [0, 100, 200, 400].iter().flat_map(|wait| (0..3).map(move |port| (port, *wait)));
    assert_eq!(waits, expected.collect::<Vec<_>>());
    for _ in 0..200 {
        servers.next_server(0);
    }
    assert_eq!(servers.next_server(0).map(|(_, wait)| wait), Some(10_000));
    assert_eq!(servers.next_server(5000).map(|(_, wait)| wait), Some(5000));
    assert_eq!(servers.next_server(5001).map(|(_, wait)| wait), Some(10_000));
    servers.connected();
    assert_eq!(servers.next_server(9).map(|(_, wait)| wait), Some(0));
    assert!(Servers::new(vec![], 3).next_server(1).is_none());
    let mut other = Servers::new((0..3).map(|port| server("a", port, true)).collect(), 4);
    assert_eq!(ports(&mut other, 3), [1, 2, 0], "the noise chooses the first one");
}

#[test]
fn a_server_tells_of_the_others() {
    let told = |servers: &mut Servers, list: &[&str]| {
        servers.told(&list.iter().map(|text| (*text).to_owned()).collect::<Vec<_>>());
    };
    let mut servers = servers(2);
    assert_eq!(ports(&mut servers, 1), [0]);
    told(&mut servers, &["a:1", "a:5", "a:6", "x y"]);
    assert_eq!(ports(&mut servers, 4), [1, 5, 6, 0]);
    assert!(servers.next_server(0).is_some_and(|(server, _)| server.is_tls && server.port == 1));
    assert_eq!(ports(&mut servers, 1), [5]);
    told(&mut servers, &["a:7"]);
    assert_eq!(ports(&mut servers, 4), [7, 0, 1, 5], "that of the connection stays, and those of the options");
    told(&mut servers, &[]);
    assert_eq!(ports(&mut servers, 4), [7, 0, 1, 5]);
}
