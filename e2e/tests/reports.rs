//! The errors that nobody catches, in a server that does as Sentry (053 FR-009, FR-010, SC-006).

#![cfg(target_os = "linux")]

use std::path::Path;
use std::time::Duration;

use rt_e2e::client::Client;
use rt_e2e::collector::Collector;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const PATIENCE: Duration = Duration::from_secs(10);

// covers 053/FR-009, 053/FR-010, 053/SC-006
#[test]
fn an_error_goes_to_the_tracker_without_what_says_who_the_client_is() {
    let tracker = Collector::start();
    let port = tracker.address.port();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let settings = format!("\n[observability]\nerrors = {{ endpoint = \"http://abc@127.0.0.1:{port}/42\" }}\n");
    let program = Toolchain::install(folder).program_set("uncaught", &folder.join("reports"), &settings);
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    client.send(
        b"GET /throws?token=hidden-query HTTP/1.1\r\nhost: a\r\ncookie: session=hidden-cookie\r\n\
          authorization: Bearer hidden-key\r\n\r\n",
    );
    let (head, body) = tracker.next(PATIENCE).expect("a report");
    assert!(head.starts_with("POST /api/42/envelope/ HTTP/1.1\r\n"), "{head}");
    assert!(head.to_ascii_lowercase().contains("sentry_key=abc"), "{head}");
    for part in [
        r#""type":"TypeError","value":"thrown by the handler""#,
        r#""transaction":"GET /throws""#,
        r#""ip_address":"127.0.0.0""#,
        r#""filename":"src/main.ts""#,
    ] {
        assert!(body.contains(part), "no {part}: {body}");
    }
    assert!(!body.contains("hidden") && !head.contains("hidden"), "{head}{body}");
    assert_eq!(server.stop().code, Some(0));
}
