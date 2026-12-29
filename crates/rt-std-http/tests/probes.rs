//! The paths that say whether a server is ready and alive (053 FR-007, D-037).

use std::net::IpAddr;

use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;
use rt_std_http::probes::{Probes, Told};

const CLIENT: &str = "10.1.2.3";

fn ip(text: &str) -> IpAddr {
    text.parse().expect("an address")
}

/// The paths with these settings.
fn probes(settings: &[(&'static str, &'static str)]) -> Probes {
    Probes::of(|key| settings.iter().find(|(own, _)| *own == key).map(|(_, value)| *value))
}

/// The answer of the server itself to a request of `client`.
fn answered(probes: &Probes, request: &Request, client: &str, is_ready: bool) -> Option<Response> {
    match probes.answer(request, ip(client), is_ready)? {
        Told::Answer(answer) => Some(answer),
        Told::Metrics => panic!("the program has the metrics"),
    }
}

fn asked(probes: &Probes, target: &str, is_ready: bool) -> Option<Response> {
    answered(probes, &Request::new("GET", target), CLIENT, is_ready)
}

/// The status and the body of an answer.
fn said(answer: Option<Response>) -> Option<(u16, String)> {
    answer.map(|answer| (answer.status, String::from_utf8(answer.body).expect("a text")))
}

#[test]
fn a_server_is_ready_until_it_stops_and_alive_until_its_end() {
    let own = Probes::default();
    assert_eq!(said(asked(&own, "/_rt/health", true)), Some((200, "ready\n".to_owned())));
    assert_eq!(said(asked(&own, "/_rt/health?from=probe", false)), Some((503, "stopping\n".to_owned())));
    for is_ready in [true, false] {
        assert_eq!(said(asked(&own, "/_rt/live", is_ready)), Some((200, "live\n".to_owned())));
    }
    let answer = asked(&own, "/_rt/live", true).expect("an answer");
    assert!(answer.headers.contains(&("Cache-Control".to_owned(), "no-store".to_owned())));
}

#[test]
fn the_other_paths_are_of_the_program() {
    for target in ["/", "/_rt/healthy", "/_rt/live/", "/_RT/live", "/_rt/", "*"] {
        assert_eq!(asked(&Probes::default(), target, true), None, "{target}");
    }
}

#[test]
fn a_path_moves_or_is_off() {
    let own = probes(&[("observability.health", "/ready"), ("observability.live", "false")]);
    assert_eq!(said(asked(&own, "/ready", true)), Some((200, "ready\n".to_owned())));
    for target in ["/_rt/health", "/_rt/live", "false", "/false"] {
        assert_eq!(asked(&own, target, true), None, "{target}");
    }
}

#[test]
fn a_client_out_of_the_list_does_not_know_that_the_path_is_there() {
    let own = probes(&[("observability.allow", "10.0.0.0/8, 2001:db8::1")]);
    let status = |client| answered(&own, &Request::new("GET", "/_rt/health"), client, true).map(|answer| answer.status);
    assert_eq!(status(CLIENT), Some(200));
    assert_eq!(status("2001:db8::1"), Some(200));
    for client in ["11.0.0.1", "2001:db8::2"] {
        assert_eq!(status(client), Some(404), "{client}");
    }
    // A method would tell it apart from one that is not there.
    let deleted = answered(&own, &Request::new("DELETE", "/_rt/health"), "11.0.0.1", true).expect("an answer");
    assert_eq!((deleted.status, deleted.headers.len()), (404, 1));
    let nobody = probes(&[("observability.allow", "")]);
    assert_eq!(said(asked(&nobody, "/_rt/live", true)).map(|(status, _)| status), Some(404));
}

#[test]
fn only_get_and_head_have_an_answer() {
    let own = Probes::default();
    let answer = |method| answered(&own, &Request::new(method, "/_rt/live"), CLIENT, true).expect("an answer");
    assert_eq!(answer("HEAD").status, 200);
    let refused = answer("POST");
    assert_eq!(refused.status, 405);
    assert!(refused.headers.contains(&("Allow".to_owned(), "GET, HEAD".to_owned())));
}

#[test]
fn the_metrics_are_those_of_the_program() {
    let told = |own: &Probes, method: &str, client| own.answer(&Request::new(method, "/_rt/metrics"), ip(client), true);
    let own = probes(&[("observability.allow", "10.0.0.0/8")]);
    assert_eq!(told(&own, "GET", CLIENT), Some(Told::Metrics));
    let status = |told| match told {
        Some(Told::Answer(answer)) => Some(answer.status),
        _ => None,
    };
    assert_eq!(status(told(&own, "GET", "11.0.0.1")), Some(404));
    assert_eq!(status(told(&own, "POST", CLIENT)), Some(405));
    assert_eq!(told(&probes(&[("observability.metrics", "false")]), "GET", CLIENT), None);
}
