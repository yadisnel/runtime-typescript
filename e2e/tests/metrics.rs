//! The metrics of the server by route, from its two cores, for a program that says nothing of them (033 FR-012, 053 FR-003,
//! FR-007).

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const USERS: &str = r#"route="/users/:id",method="GET""#;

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
    has(&format!(r#"rt_http_request_duration_seconds_count{{{USERS}}} {}"#, 2 * asked));
    has(&format!(r#"rt_http_request_duration_seconds_bucket{{{USERS},le="+Inf"}} {}"#, 2 * asked));
    has(&format!(r#"rt_http_response_bytes_total{{route="/users/:id"}} {}"#, 5 * asked));
    has(&format!(r#"rt_http_connections_open{{protocol="http/1.1"}} {asked}"#));
    has(r#"rt_http_connections_open{protocol="h2"} 0"#);
    has("rt_http_streams_open 0");
    // No client chooses a label: neither the paths nor the parameters are there.
    assert!(!text.contains("/none") && !text.contains("345"), "{text}");
    // The request that collected them had not ended.
    let own = r#"rt_http_requests_total{route="",method="GET",status="2xx"}"#;
    assert!(!text.contains(own), "{text}");
    assert!(clients[1].get("/_rt/metrics").body.contains(own));
}
