//! The slow operations of the standard library leave their core free.

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

// covers 046/FR-004, 051/FR-004
#[test]
fn a_core_answers_others_while_a_slow_operation_runs() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("blocking", &folder.join("blocking"));
    for operation in ["/argon2", "/pbkdf2", "/rsa", "/image"] {
        let server = Server::start(&program, &[("RT_CORES", "1")]);
        let mut slow = Client::connect(server.address);
        slow.send(format!("GET {operation} HTTP/1.1\r\nhost: localhost\r\n\r\n").as_bytes());
        // On the core it would start and end between two answers.
        let mut others = Client::connect(server.address);
        let seen = std::iter::repeat_with(|| others.get("/seen").body).find(|seen| seen != "0 0");
        assert_eq!(seen.as_deref(), Some("1 0"), "{operation}");
        assert_eq!(slow.answer().body, "done", "{operation}");
        assert_eq!(others.get("/seen").body, "0 1", "{operation}");
    }
}
