//! The scheduled jobs of a process, from its path and from the command line (044 FR-022).

#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::Command;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

// covers 044/FR-022
#[test]
fn a_job_is_listed_and_runs_when_it_is_asked_for() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("jobs");
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let program = toolchain.program("scheduled", &folder);
    let project = folder.join("scheduled");
    let server = Server::run(Command::new(&program).current_dir(&project), &[("RT_CORES", "2")]);
    let rt = |arguments: &[&str]| {
        let output = toolchain.rt().arg("jobs").args(arguments).current_dir(&project).output().expect("rt runs");
        let text = String::from_utf8(output.stdout).expect("a text");
        (output.status.code(), text, String::from_utf8(output.stderr).expect("a text"))
    };

    // Several connections, so that the core that does not run the jobs has requests too.
    for _ in 0..8 {
        let answer = Client::connect(server.address).get("/_rt/jobs");
        assert_eq!((answer.status, answer.header("content-type")), (200, Some("application/json")));
        let known = r#"[{"name":"clean","cron":"0 3 1 1 *","timezone":"Europe/Madrid","next":""#;
        assert!(answer.body.starts_with(known), "{}", answer.body);
        assert!(answer.body.ends_with(r#""running":0,"last":null}]"#), "{}", answer.body);
    }
    let (code, list, _) = rt(&["list"]);
    assert!(code == Some(0) && list.contains("0 3 1 1 * Europe/Madrid"), "{list}");

    let (code, done, error) = rt(&["run", "clean", "--json"]);
    assert!(code == Some(0) && done.contains(r#""result":"done""#), "{done}{error}");
    let (code, failed, _) = rt(&["run", "clean"]);
    assert!(code == Some(1) && failed.contains("TypeError: broken"), "{failed}");
    let (code, _, unknown) = rt(&["run", "other"]);
    assert!(code == Some(1) && unknown.contains("There is no job"), "{unknown}");
    let (_, history, _) = rt(&["history", "clean"]);
    assert_eq!(history.lines().count(), 3, "{history}");
    let page = Client::connect(server.address).get("/_rt/jobs").body;
    assert!(page.contains(r#""result":"failed""#), "{page}");

    // Only the user of the process opens the folder of the socket.
    let sockets = project.join(".rt/jobs/run").metadata().expect("the folder of the socket");
    assert_eq!(sockets.permissions().mode() & 0o777, 0o700);
    assert_eq!(server.stop().code, Some(0));
    let (code, _, nobody) = rt(&["list"]);
    assert!(code == Some(1) && nobody.contains("no process with jobs"), "{nobody}");
}
