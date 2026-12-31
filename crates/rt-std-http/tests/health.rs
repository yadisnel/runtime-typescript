//! The paths where a balancer asks how the process is.

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use rt_abi::lifecycle::Phase;
use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;
use rt_std_http::health::{CONFIG, Health, JOBS, NoProfile, SCRAPE, Told, counted, is_own, profiled, starting};

const PEER: IpAddr = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 7));

fn asked(method: &str, target: &str) -> Request {
    Request::new(method, target)
}

/// The answer of the server itself.
fn answered(health: &Health, request: &Request, client: IpAddr, phase: Phase) -> Option<Response> {
    match health.answer(request, client, phase)? {
        Told::Answer(answer) => Some(answer),
        other => panic!("{other:?} is no answer of the server itself"),
    }
}

fn status(health: &Health, method: &str, target: &str, phase: Phase) -> Option<(u16, String)> {
    let answer = answered(health, &asked(method, target), PEER, phase)?;
    Some((answer.status, String::from_utf8(answer.body).expect("a text")))
}

fn with(setting: &'static str, value: &'static str) -> Health {
    Health::of(|key| (key == setting).then_some(value))
}

#[test]
fn a_process_is_ready_between_its_start_and_its_end() {
    let health = Health::default();
    let phases = [
        (Phase::Starting, 503, "starting\n"),
        (Phase::Ready, 200, "ready\n"),
        (Phase::Draining, 503, "stopping\n"),
        (Phase::Stopping, 503, "stopping\n"),
    ];
    for (phase, expected, text) in phases {
        assert_eq!(status(&health, "GET", "/_rt/health?x=1", phase), Some((expected, text.to_owned())));
        assert_eq!(status(&health, "HEAD", "/_rt/live", phase), Some((200, "alive\n".to_owned())));
    }
}

#[test]
fn other_paths_are_of_the_program() {
    let health = Health::default();
    for path in ["/", "/_rt/healthy", "/_rt/health/", "/_rt/metrics/"] {
        assert_eq!(status(&health, "GET", path, Phase::Ready), None, "{path}");
    }
}

#[test]
fn the_project_moves_a_path_or_turns_it_off() {
    let moved = with("observability.health", "/up");
    assert_eq!(status(&moved, "GET", "/up", Phase::Ready).map(|(status, _)| status), Some(200));
    assert_eq!(status(&moved, "GET", "/_rt/health", Phase::Ready), None);
    let off = with("observability.live", "false");
    assert_eq!(status(&off, "GET", "/_rt/live", Phase::Ready), None);
    assert_eq!(status(&off, "GET", "false", Phase::Ready), None);
    assert!(status(&off, "GET", "/_rt/health", Phase::Ready).is_some());
}

#[test]
fn only_the_addresses_of_the_project_may_ask() {
    let near = with("observability.allow", "10.0.0.0/8,::1/128");
    assert_eq!(status(&near, "GET", "/_rt/health", Phase::Ready).map(|(status, _)| status), Some(200));
    let far = with("observability.allow", "192.168.0.0/16");
    assert_eq!(status(&far, "GET", "/_rt/health", Phase::Ready).map(|(status, _)| status), Some(403));
    let mapped = IpAddr::V6(Ipv4Addr::new(10, 0, 0, 7).to_ipv6_mapped());
    let answer = answered(&near, &asked("GET", "/_rt/live"), mapped, Phase::Ready).expect("an answer");
    assert_eq!(answer.status, 200);
}

#[test]
fn the_list_of_the_functions_is_for_the_same_addresses() {
    let far = |key: &str| match key {
        "observability.allow" => Some("192.168.0.0/16"),
        "routing.base_path" => Some("/shop/"),
        _ => None,
    };
    let status = |health: &Health, target| status(health, "GET", target, Phase::Ready).map(|(status, _)| status);
    let based = Health::of(far);
    assert_eq!(status(&based, "/shop/_rt/fn?a"), Some(403));
    // The functions themselves are for everybody.
    assert_eq!(status(&based, "/shop/_rt/fn/abc"), None);
    assert_eq!(status(&with("observability.allow", "192.168.0.0/16"), "/_rt/fn"), Some(403));
    assert_eq!(status(&with("observability.allow", "10.0.0.0/8"), "/_rt/fn"), None);
    assert_eq!(status(&Health::default(), "/_rt/fn"), None);
}

#[test]
fn a_rule_of_the_project_does_not_open_the_list_of_the_functions() {
    let far = with("observability.allow", "192.168.0.0/16");
    for (target, is_hidden) in [("/_rt/fn", true), ("/_rt/fn?a", true), ("/_rt/fn/abc", false), ("/", false)] {
        assert_eq!(far.hides(target, PEER), is_hidden, "{target}");
        assert!(!with("observability.allow", "10.0.0.0/8").hides(target, PEER), "{target}");
        assert!(!Health::default().hides(target, PEER), "{target}");
    }
}

#[test]
fn the_metrics_are_those_of_the_program() {
    let told = |own: &Health, method: &str| own.answer(&asked(method, "/_rt/metrics"), PEER, Phase::Draining);
    assert_eq!(told(&Health::default(), "GET"), Some(Told::Metrics));
    let refused = |told| match told {
        Some(Told::Answer(answer)) => Some(answer.status),
        _ => None,
    };
    assert_eq!(refused(told(&Health::default(), "POST")), Some(405));
    assert_eq!(refused(told(&with("observability.allow", "192.168.0.0/16"), "GET")), Some(403));
    assert_eq!(told(&with("observability.metrics", "false"), "GET"), None);
}

#[test]
fn the_jobs_are_those_of_the_program() {
    let told = |own: &Health, method: &str| own.answer(&asked(method, "/_rt/jobs"), PEER, Phase::Ready);
    assert_eq!(told(&Health::default(), "GET"), Some(Told::Jobs));
    let status = |told| match told {
        Some(Told::Answer(answer)) => Some(answer.status),
        _ => None,
    };
    assert_eq!(status(told(&Health::default(), "DELETE")), Some(405));
    assert_eq!(status(told(&with("observability.allow", "192.168.0.0/16"), "GET")), Some(403));
    assert!(is_own(JOBS) && is_own(SCRAPE) && !is_own("GET"));
}

#[test]
fn a_program_that_says_so_gives_its_settings() {
    let told = |own: &Health, method: &str| own.answer(&asked(method, "/_rt/config?a"), PEER, Phase::Ready);
    for off in [Health::default(), with("observability.config", "false")] {
        assert_eq!(told(&off, "GET"), None);
    }
    let own = with("observability.config", "true");
    assert_eq!((told(&own, "GET"), told(&own, "HEAD")), (Some(Told::Config), Some(Told::Config)));
    let status = |told| match told {
        Some(Told::Answer(answer)) => Some(answer.status),
        _ => None,
    };
    assert_eq!(status(told(&own, "PUT")), Some(405));
    let far = Health::of(|key| match key {
        "observability.config" => Some("true"),
        "observability.allow" => Some("192.168.0.0/16"),
        _ => None,
    });
    assert_eq!(status(told(&far, "GET")), Some(403));
}

#[test]
fn what_the_program_answers_is_asked_with_a_method_of_the_server() {
    let methods = [Told::Metrics, Told::Jobs, Told::Config].map(|told| told.method());
    assert_eq!(methods, [Some(SCRAPE), Some(JOBS), Some(CONFIG)]);
    assert!(methods.into_iter().flatten().all(is_own));
    assert_eq!(Told::Heap.method(), None);
}

/// The rows of the contract: a path, its default and who may ask.
fn reserved() -> Vec<[&'static str; 3]> {
    let contract = include_str!("../../../contracts/reserved-paths.md");
    let cells = |line: &'static str| {
        let mut cells = line.trim_matches('|').split('|').map(|cell| cell.trim().trim_matches('`'));
        Some([cells.next()?, cells.next()?, cells.next()?])
    };
    contract.lines().filter(|line| line.starts_with("| `/")).filter_map(cells).collect()
}

#[test]
fn each_restricted_path_of_the_contract_has_its_default_and_its_addresses() {
    let far = Health::of(|key| match key {
        "observability.config" | "observability.profiling" => Some("true"),
        "observability.allow" => Some("192.168.0.0/16"),
        _ => None,
    });
    let restricted: Vec<_> = reserved().into_iter().filter(|[_, _, access]| access.starts_with("restricted")).collect();
    assert_eq!(restricted.len(), 7, "{restricted:?}");
    for [path, default, _] in restricted {
        let asked = asked("GET", path);
        let is_on = Health::default().answer(&asked, PEER, Phase::Ready).is_some();
        assert_eq!(is_on, default == "on", "{path}");
        assert_eq!(answered(&far, &asked, PEER, Phase::Ready).map(|answer| answer.status), Some(403), "{path}");
    }
}

#[test]
fn only_reads_have_an_answer() {
    let answer = answered(&Health::default(), &asked("POST", "/_rt/health"), PEER, Phase::Ready).expect("an answer");
    assert_eq!(answer.status, 405);
    assert!(answer.headers.contains(&("Allow".to_owned(), "GET, HEAD".to_owned())));
}

#[test]
fn a_request_that_comes_too_soon_may_come_again() {
    let answer = starting();
    assert_eq!(answer.status, 503);
    assert!(answer.headers.contains(&("Retry-After".to_owned(), "1".to_owned())));
}

#[test]
fn a_program_that_says_so_gives_a_profile() {
    let health = with("observability.profiling", "true");
    for (target, seconds) in
        [("/_rt/debug/profile", 30), ("/_rt/debug/profile?seconds=1", 1), ("/_rt/debug/profile?a=b&seconds=300", 300)]
    {
        let told = health.answer(&asked("GET", target), PEER, Phase::Ready);
        assert_eq!(told, Some(Told::Profile(Duration::from_secs(seconds))), "{target}");
    }
    let told = health.answer(&asked("GET", "/_rt/debug/heap"), PEER, Phase::Ready);
    assert_eq!(told, Some(Told::Heap));
    for wrong in ["0", "301", "-1", "a", ""] {
        let answer = status(&health, "GET", &format!("/_rt/debug/profile?seconds={wrong}"), Phase::Ready);
        assert_eq!(answer, Some((400, "seconds goes from 1 to 300\n".to_owned())), "{wrong}");
    }
    assert_eq!(status(&health, "POST", "/_rt/debug/profile", Phase::Ready).map(|(status, _)| status), Some(405));
    for off in [Health::default(), with("observability.profiling", "false")] {
        assert_eq!(status(&off, "GET", "/_rt/debug/profile", Phase::Ready), None);
        assert_eq!(status(&off, "GET", "/_rt/debug/heap", Phase::Ready), None);
    }
}

#[test]
fn who_asks_for_a_profile_reads_why_there_is_none() {
    let read = |answer: Response| (answer.status, String::from_utf8(answer.body).expect("a text"));
    assert_eq!(read(profiled(Err(NoProfile::Another))), (409, "another profile is being taken\n".to_owned()));
    assert_eq!(read(profiled(Err(NoProfile::Refused("no".to_owned())))), (503, "no\n".to_owned()));
    let heap = counted(b"{}".to_vec());
    assert_eq!((heap.status, heap.headers[0].1.as_str(), heap.body.as_slice()), (200, "application/json", &b"{}"[..]));
    let whole = profiled(Ok(b"gz".to_vec()));
    assert_eq!((whole.status, whole.body.as_slice()), (200, b"gz".as_slice()));
}

#[test]
fn the_images_are_of_the_program_and_off_until_it_has_them() {
    let row = reserved().into_iter().find(|[path, ..]| *path == "/_rt/img").expect("the row of the images");
    assert_eq!(row, ["/_rt/img", "off until `imageRoute` is in a route", "public, allow-listed sources"]);
    // The addresses of the balancer are not asked: the router of the program answers, with a 404 when it has no such route.
    let near = with("observability.allow", "192.168.0.0/16");
    for health in [&Health::default(), &near] {
        assert_eq!(status(health, "GET", "/_rt/img?src=a&w=16", Phase::Ready), None);
    }
}
