//! The migrations of a server when it starts (054 FR-002), and in `rt dev` when a file is added (041 FR-009).

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, copy_folder, root};

const PATIENCE: Duration = Duration::from_secs(20);
const SECOND: &str = "alter table users add column name text;\n";

fn toolchain() -> &'static Toolchain {
    static TOOLCHAIN: OnceLock<Toolchain> = OnceLock::new();
    TOOLCHAIN.get_or_init(|| Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR"))))
}

/// A copy of the project for the test `name`, without a database.
fn project(name: &str) -> PathBuf {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("migrations-{name}"));
    let _ = fs::remove_dir_all(&place);
    copy_folder(&root().join("e2e/programs/migrated"), &place.join("project"));
    place
}

fn answer(server: &Server) -> String {
    Client::connect(server.address).get("/").body
}

// covers 054/FR-002
#[test]
fn the_migrations_run_once_before_the_first_request() {
    let place = project("start");
    let program = toolchain().program("migrated", &place.join("built"));
    let database = place.join("data.db");
    let variables = [("RT_CORES", "4"), ("DATABASE", database.to_str().expect("a text"))];
    let start = || Server::run(Command::new(&program).current_dir(place.join("project")), &variables);

    let server = start();
    assert_eq!(answer(&server), "0001_users");
    assert_eq!(server.stop().errors.matches("migrated 0001_users\n").count(), 1, "core 0 runs them");

    let server = start();
    assert_eq!(answer(&server), "0001_users");
    assert_eq!(server.stop().errors.matches("migrated").count(), 0);

    fs::write(place.join("project/migrations/0002_wrong.sql"), "create tabel t;\n").expect("written");
    let mut command = Command::new(&program);
    let output = command.current_dir(place.join("project")).envs(variables).env("PORT", "0").output();
    let output = output.expect("it runs");
    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
}

// covers 041/FR-009
#[test]
fn a_new_migration_runs_in_development() {
    let place = project("dev");
    let folder = place.join("project");
    let manifest = fs::read_to_string(folder.join("rt.toml")).expect("the manifest");
    fs::write(folder.join("rt.toml"), manifest.replace("migrate = true\n", "")).expect("written");
    let (cache, database) = (place.join("cache"), place.join("data.db"));
    let variables = [
        ("XDG_CACHE_HOME", cache.to_str().expect("a text")),
        ("DATABASE", database.to_str().expect("a text")),
        ("RT_CORES", "2"),
    ];
    // The program runs in the folder of the project, wherever the command does.
    let server = Server::run(toolchain().rt().arg("dev").current_dir(folder.join("src")), &variables);
    assert_eq!(answer(&server), "0001_users");

    fs::write(folder.join("migrations/0002_names.sql"), SECOND).expect("written");
    let start = Instant::now();
    while answer(&server) != "0001_users 0002_names" {
        assert!(start.elapsed() < PATIENCE, "the migration does not run");
        thread::sleep(Duration::from_millis(20));
    }
}
