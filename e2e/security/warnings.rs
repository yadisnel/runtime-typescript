//! What a program says as it starts of each protection that its project turns off (056 FR-004, SC-002).

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, done};

const WARNING: &str = "in `rt.toml` turns off a protection of the answers";
/// The keys of `[security]` that `false` turns off, with the header that each one takes out.
const PROTECTIONS: [(&str, &str); 3] =
    [("headers", "x-content-type-options"), ("csp", "content-security-policy"), ("frame", "x-frame-options")];

/// What the program has told besides the backend of its cores, which it always does (002 FR-021).
fn warnings(server: Server) -> String {
    let errors = server.stop().errors;
    errors.split_inclusive('\n').filter(|line| !line.contains(" reactor backend ")).collect()
}

// covers 056/FR-004, 056/SC-002
#[test]
fn a_protection_that_is_off_is_told_as_the_program_starts() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let project = folder.join("weakened");
    let program = toolchain.program("attacked", &project);
    let manifest = project.join("attacked/rt.toml");
    let usual = fs::read_to_string(&manifest).expect("the manifest");

    let server = Server::start(&program, &[]);
    let answer = Client::connect(server.address).get("/page");
    for (key, header) in PROTECTIONS {
        assert!(answer.header(header).is_some(), "{key} is on when the project does not say it");
    }
    assert_eq!(answer.header("strict-transport-security"), None, "without TLS no browser listens to it");
    assert_eq!(warnings(server), "");

    for (key, header) in PROTECTIONS {
        fs::write(&manifest, format!("{usual}\n[security]\n{key} = false\n")).expect("the manifest");
        done(toolchain.rt().arg("build").current_dir(project.join("attacked")));
        let server = Server::start(&program, &[]);
        assert_eq!(Client::connect(server.address).get("/page").header(header), None, "{key}");
        let errors = warnings(server);
        assert_eq!(errors, format!("warning: `security.{key} = false` {WARNING}\n"));
        let listed = done(toolchain.rt().args(["check", "--security"]).current_dir(project.join("attacked")));
        let listed = String::from_utf8(listed.stdout).expect("a text");
        assert!(listed.contains(&format!("security.{key} = false (off)\n")), "{listed}");
    }

    fs::write(&manifest, format!("{usual}\n[security]\nhsts = false\n")).expect("the manifest");
    done(toolchain.rt().arg("build").current_dir(project.join("attacked")));
    let errors = warnings(Server::start(&program, &[]));
    assert_eq!(errors, format!("warning: `security.hsts = false` {WARNING}\n"));
}
