//! What the browsers send to a server under a base path: the Web Vitals of a page and an error of an island.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::browser::Browser;
use rt_e2e::client::{Answer, Client};
use rt_e2e::collector::Collector;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const PATIENCE: Duration = Duration::from_secs(10);
/// The time that a browser may take to open a page and to leave it.
const BROWSER: Duration = Duration::from_secs(30);
const STEP: Duration = Duration::from_millis(50);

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

#[test]
fn a_browser_sends_how_its_page_went_and_the_error_of_its_island() {
    let tracker = Collector::start();
    let port = tracker.address.port();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("measured");
    let _ = std::fs::remove_dir_all(&folder);
    let settings = format!(
        "\n[routing]\nbase_path = \"/app\"\n[observability]\nrum = {{ sample = 1 }}\n\
         errors = {{ endpoint = \"http://abc@127.0.0.1:{port}/42\" }}\n"
    );
    let program = Toolchain::install(&folder).program_set("measured", &folder.join("program"), &settings);
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let url = format!("http://localhost:{}/app", server.address.port());
    let _browser = Browser::open(&url, &folder.join("profile"));

    let (_, report) = tracker.next(BROWSER).expect("a report");
    for part in [
        r#""type":"RangeError","value":"out of range""#,
        r#""tags":{"kind":"island","island":"cart"}"#,
        r#""transaction":"GET /""#,
    ] {
        assert!(report.contains(part), "no {part}: {report}");
    }
    let start = Instant::now();
    loop {
        let metrics = Client::connect(server.address).get("/_rt/metrics").body;
        if metrics.lines().any(|line| line == r#"rt_web_vitals_ttfb_seconds_count{route="/"} 1"#) {
            break;
        }
        assert!(start.elapsed() < BROWSER, "the page sent nothing: {metrics}");
        thread::sleep(STEP);
    }
}

#[test]
fn each_vital_is_the_one_of_a_visit_in_both_browsers() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("vitals");
    let _ = std::fs::remove_dir_all(&folder);
    let toolchain = Toolchain::install(&folder);
    let project = folder.join("program");
    let program = toolchain.program_set("measured", &project, "\n[observability]\nrum = { sample = 1 }\n");
    assert!(program.starts_with(&project), "{}", program.display());
    let output = toolchain
        .rt()
        .args(["test", "tests/vitals.test.ts"])
        .current_dir(project.join("measured"))
        .output()
        .expect("rt runs");
    let out = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.contains("2 passed, 0 failed"), "{out}");
}
