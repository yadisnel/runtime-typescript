//! The metrics of the server by route, from its two cores, for a program that says nothing of them (033 FR-012, 053 FR-003,
//! FR-007).

#![cfg(target_os = "linux")]

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, root};

const CONTRACT: &str = "specs/053-observability/contracts/builtin-metrics.md";
/// How long the code of the requests has to end.
const PATIENCE: Duration = Duration::from_secs(4);
const PAUSE: Duration = Duration::from_millis(20);
/// How the metrics begin that every server has, whatever its program does.
const OF_EACH_SERVER: [&str; 9] = [
    "rt_http_",
    "rt_http2_",
    "rt_gc_",
    "rt_heap_",
    "rt_arena_",
    "rt_reactor_",
    "rt_blocking_",
    "rt_core_",
    "rt_build_",
];

const USERS: &str = r#"route="/users/:id",method="GET""#;

/// The metrics of the contract that every server has.
fn promised() -> Vec<String> {
    let contract = std::fs::read_to_string(root().join(CONTRACT)).expect("the contract");
    let cells = contract.lines().filter_map(|line| line.strip_prefix("| ")?.split(" | ").next());
    let names =
        cells.flat_map(|cell| cell.split('`')).filter(|name| OF_EACH_SERVER.iter().any(|own| name.starts_with(own)));
    names.map(str::to_owned).collect()
}

// covers 033/FR-012, 053/FR-002, 053/FR-003, 053/FR-007
#[test]
fn each_route_has_its_requests_times_and_bytes() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("metrics", &folder.join("metrics"));
    let server = Server::start(&program, &[("RT_CORES", "2")]);
    // Several connections, so that both cores have requests.
    let mut clients: Vec<Client> = (0..8).map(|_| Client::connect(server.address)).collect();
    for client in &mut clients {
        assert_eq!(client.get("/users/12").body, "12");
        assert_eq!(client.get("/users/345").body, "345");
        assert_eq!(client.get("/none").status, 404);
    }
    let asked = clients.len();
    let answer = clients[0].get("/_rt/metrics");
    assert_eq!(answer.status, 200);
    let text = answer.body;
    let has = |line: &str| assert!(text.lines().any(|own| own == line), "no line is {line}: {text}");
    has(&format!(r#"rt_http_requests_total{{{USERS},status="2xx"}} {}"#, 2 * asked));
    has(&format!(r#"rt_http_requests_total{{route="",method="GET",status="4xx"}} {asked}"#));
    has(&format!(r"rt_http_request_duration_seconds_count{{{USERS}}} {}", 2 * asked));
    has(&format!(r#"rt_http_request_duration_seconds_bucket{{{USERS},le="+Inf"}} {}"#, 2 * asked));
    has(&format!(r#"rt_http_response_bytes_total{{route="/users/:id"}} {}"#, 5 * asked));
    has(&format!(r#"rt_http_connections_open{{protocol="http/1.1"}} {asked}"#));
    has(r#"rt_http_connections_open{protocol="h2"} 0"#);
    has("rt_http_streams_open 0");
    let promised = promised();
    assert!(promised.len() > 10, "{promised:?}");
    for name in promised {
        assert!(text.contains(&format!("# TYPE {name} ")), "{name} is not in {text}");
    }
    // No client chooses a label: neither the paths nor the parameters are there.
    let of_requests: Vec<&str> = text.lines().filter(|line| line.starts_with("rt_http_")).collect();
    assert!(!of_requests.iter().any(|line| line.contains("/none") || line.contains("345")), "{text}");
    // The two cores, and what each request took.
    for core in [0, 1] {
        let tasks = format!(r#"rt_reactor_tasks_total{{core="{core}"}} "#);
        let count = text.lines().find_map(|line| line.strip_prefix(&tasks)).expect("the tasks of the core");
        assert_ne!(count, "0");
    }
    assert!(text.contains(r#"rt_build_info{version=""#), "{text}");
    // The request that collected them had not ended, and the one before it counts. Those of the health came first.
    let own = |text: &str| -> usize {
        let line = r#"rt_http_requests_total{route="",method="GET",status="2xx"} "#;
        text.lines().find_map(|own| own.strip_prefix(line)).map_or(0, |count| count.parse().expect("a number"))
    };
    let next = clients[1].get("/_rt/metrics").body;
    assert_eq!(own(&next), own(&text) + 1, "{next}");
    each_request_is_counted(&mut clients[2], 3 * asked);
    a_client_of_http2_that_abuses_is_counted(&server, &mut clients[3]);
}

/// A client that sends more PING frames than its budget loses its connection, and the metrics have it.
fn a_client_of_http2_that_abuses_is_counted(server: &Server, client: &mut Client) {
    let settings = [0, 0, 0, 4, 0, 0, 0, 0, 0];
    let ping = [&[0, 0, 8, 6, 0, 0, 0, 0, 0][..], &[0; 8]].concat();
    let mut stream = TcpStream::connect(server.address).expect("a connection");
    let sent = [&b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"[..], &settings, &ping.repeat(50)].concat();
    stream.write_all(&sent).expect("the frames go");
    stream.read_to_end(&mut Vec::new()).expect("the server closes");
    let text = client.get("/_rt/metrics").body;
    for line in [r#"rt_http2_abuse_total{kind="pings"} 1"#, r#"rt_http2_abuse_total{kind="stalls"} 0"#] {
        assert!(text.lines().any(|own| own == line), "no line is {line}: {text}");
    }
}

/// Waits until the histograms of the requests have the `asked` ones: a request counts when its code ends, which is after
/// its client has the answer. Those that ask for the metrics may be there too.
fn each_request_is_counted(client: &mut Client, asked: usize) {
    let begin = Instant::now();
    // The test asked for the metrics twice before.
    for scrapes in 2.. {
        let text = client.get("/_rt/metrics").body;
        let counts = ["rt_arena_bytes_per_request_count ", "rt_heap_allocations_per_request_count "].map(|name| {
            let count = text.lines().find_map(|line| line.strip_prefix(name)).expect("the histogram");
            count.parse::<usize>().expect("a number")
        });
        assert!(counts.iter().all(|count| *count <= asked + scrapes), "{counts:?} requests of {asked}: {text}");
        if counts.iter().all(|count| *count >= asked) {
            return;
        }
        assert!(begin.elapsed() < PATIENCE, "{counts:?} requests of {asked}: {text}");
        thread::sleep(PAUSE);
    }
}
