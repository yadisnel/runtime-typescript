//! What the browsers send to a server under a base path: the Web Vitals of a page and an error of an island.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::time::Duration;

use rt_e2e::client::{Answer, Client};
use rt_e2e::collector::Collector;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const PATIENCE: Duration = Duration::from_secs(10);

/// Sends `body` to `path` as `navigator.sendBeacon` does.
fn beacon(client: &mut Client, path: &str, body: &str) -> Answer {
    let head = format!("POST {path} HTTP/1.1\r\nhost: localhost\r\ncontent-type: text/plain;charset=UTF-8\r\n");
    client.send(format!("{head}content-length: {}\r\n\r\n{body}", body.len()).as_bytes());
    client.answer()
}

#[test]
fn the_beacons_of_a_page_are_metrics_and_reports() {
    let tracker = Collector::start();
    let port = tracker.address.port();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let settings = format!(
        "\n[routing]\nbase_path = \"/app\"\ntrailing_slash = \"always\"\n[observability]\nrum = {{ sample = 0.5 }}\n\
         errors = {{ endpoint = \"http://abc@127.0.0.1:{port}/42\" }}\n"
    );
    let program = Toolchain::install(folder).program_set("metrics", &folder.join("beacons"), &settings);
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    assert_eq!(client.get("/app/users/12/").body, "12");

    let vitals = r#"{"path":"/app/users/12/","lcp":2100,"cls":0.02}"#;
    assert_eq!(beacon(&mut client, "/app/_rt/vitals", vitals).status, 204);
    assert_eq!(beacon(&mut client, "/app/_rt/vitals", "{").status, 400);
    let metrics = client.get("/_rt/metrics").body;
    for line in
        [r#"rt_web_vitals_lcp_seconds_sum{route="/users/:id"} 2.1"#, r#"rt_web_vitals_cls_count{route="/users/:id"} 1"#]
    {
        assert!(metrics.lines().any(|own| own == line), "no line is {line}: {metrics}");
    }

    let stack = "price@http://localhost/app/_a/cart.js?key=hidden:1:20";
    let error = format!(
        r#"{{"path":"/app/users/12/","island":"cart","name":"TypeError","message":"no price","stack":"{stack}"}}"#
    );
    assert_eq!(beacon(&mut client, "/app/_rt/client-errors", &error).status, 204);
    let (_, report) = tracker.next(PATIENCE).expect("a report");
    for part in [
        r#""type":"TypeError","value":"no price""#,
        r#""tags":{"kind":"island","island":"cart"}"#,
        r#""transaction":"GET /users/:id""#,
        r#""filename":"/app/_a/cart.js""#,
    ] {
        assert!(report.contains(part), "no {part}: {report}");
    }
    assert!(!report.contains("hidden"), "{report}");
    assert_eq!(server.stop().code, Some(0));
}
