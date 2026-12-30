//! The settings of an application when its process starts and while it runs (039 FR-002, FR-004, 054 FR-001, FR-002).

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const PATIENCE: Duration = Duration::from_secs(10);
/// How many connections ask, for all the cores to have some.
const CONNECTIONS: usize = 32;
const WRONG: &str = "APP_GREETING: required, set it in the environment or rt.config.toml";

fn program() -> &'static Path {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
        Toolchain::install(folder).program("configured", &folder.join("configured"))
    })
}

/// A settings file of one test.
fn file(name: &str, text: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("configured-{name}.toml"));
    fs::write(&path, text).expect("the settings are written");
    path
}

fn output(arguments: &[&str], variables: &[(&str, &str)]) -> Output {
    let mut command = Command::new(program());
    command.args(arguments).env("PORT", "0").env("RT_CORES", "4").envs(variables.iter().copied());
    command.output().expect("it runs")
}

/// Whether every connection gets `body` before long.
fn all_answer(server: &Server, body: &str) -> bool {
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        if (0..CONNECTIONS).all(|_| Client::connect(server.address).get("/").body == body) {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

// covers 039/FR-002, 054/FR-002
#[test]
fn a_server_does_not_listen_with_wrong_settings() {
    let output = output(&[], &[]);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(78), "{errors}");
    assert_eq!(errors.matches(WRONG).count(), 1, "one core says it for all");
    assert!(errors.lines().all(|line| line == WRONG || line.contains(" reactor backend ")), "{errors}");
}

// covers 039/FR-002, 054/FR-001
#[test]
fn the_configuration_is_checked_without_serving() {
    let wrong = output(&["--check-config"], &[]);
    let errors = String::from_utf8_lossy(&wrong.stderr);
    assert_eq!((wrong.status.code(), errors.trim_end()), (Some(78), WRONG));
    let right = output(&["--check-config"], &[("APP_GREETING", "hello")]);
    let text = String::from_utf8_lossy(&right.stdout);
    assert_eq!((right.status.code(), text.as_ref()), (Some(0), "the configuration is right\n"));
}

// covers 039/FR-003
#[test]
fn the_settings_are_shown_without_the_secrets() {
    let server = Server::start(program(), &[("RT_CORES", "2"), ("APP_GREETING", "hello"), ("APP_TOKEN", "a secret")]);
    for _ in 0..CONNECTIONS {
        let answer = Client::connect(server.address).get("/_rt/config");
        assert_eq!((answer.status, answer.header("content-type")), (200, Some("application/json")));
        assert_eq!(answer.header("cache-control"), Some("no-store"));
        assert_eq!(answer.body, r#"{"greeting":"hello","size":1,"token":"***"}"#);
    }
    assert_eq!(server.stop().code, Some(0));
}

// covers 039/FR-004
#[test]
fn a_reload_changes_the_settings_of_every_core() {
    let path = file("reload", "greeting = \"first\"\n");
    let variables = [("RT_CORES", "2"), ("RT_CONFIG", path.to_str().expect("a path in UTF-8"))];
    let server = Server::start(program(), &variables);
    assert!(all_answer(&server, "first 1"));

    file("reload", "greeting = \"second\"\nsize = 2\n");
    server.signal("HUP");
    assert!(all_answer(&server, "second 2"));

    file("reload", "greeting = \"third\"\nsize = \"big\"\n");
    server.signal("HUP");
    thread::sleep(Duration::from_millis(200));
    assert!(all_answer(&server, "second 2"), "wrong settings change nothing");

    let ended = server.stop();
    let said = ended.errors.matches("The settings stay as they were").count();
    assert_eq!((ended.code, said), (Some(0), 1), "{}", ended.errors);
}
