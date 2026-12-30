//! The executables that `rt build --release` makes with LLVM (052): they answer as those of a development build, with
//! either way to optimize the whole program and with a profile, and the same sources give the same bytes.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// The requests of a run that writes a profile.
const PROFILED: usize = 200;

fn toolchain() -> &'static Toolchain {
    static TOOLCHAIN: OnceLock<Toolchain> = OnceLock::new();
    TOOLCHAIN.get_or_init(|| Toolchain::install(folder()))
}

fn folder() -> &'static Path {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
}

/// `examples/hello` built with `options` in the folder `name`.
fn hello(name: &str, options: &[&str]) -> PathBuf {
    toolchain().example_with("hello", &folder().join("release").join(name), options)
}

/// Checks what the server at `program` answers.
fn check(program: &Path, name: &str) {
    let server = Server::start(program, &[("RT_CORES", "2")]);
    let mut client = Client::connect(server.address);
    let answers = ["/", "/json", "/other"].map(|path| client.get(path)).map(|answer| (answer.status, answer.body));
    let expected = [(200, "Hello, world!"), (200, r#"{"message":"Hello, world!"}"#), (404, "Not found")];
    assert_eq!(answers, expected.map(|(status, body)| (status, body.to_owned())), "{name}");
    assert_eq!(server.stop().code, Some(0), "{name}");
}

// covers 052/FR-001, 052/FR-004, 052/FR-005
#[test]
fn a_release_answers_as_a_development_build() {
    for (name, options) in [("full", &["--release"][..]), ("thin", &["--release", "--lto", "thin"])] {
        check(&hello(name, options), name);
    }
}

// covers 052/FR-005
#[test]
fn two_releases_have_the_same_bytes() {
    let [first, second] = ["first", "second"].map(|name| {
        let place = folder().join("release").join(name);
        let _ = fs::remove_dir_all(place.join("hello"));
        fs::read(hello(name, &["--release"])).expect("the executable")
    });
    assert!(first == second, "two builds of the same sources differ");
}

// covers 052/FR-003, 052/FR-006
#[test]
fn a_stack_of_a_release_has_the_lines_of_the_program() {
    for (name, options) in [("lines-full", &["--release"][..]), ("lines-thin", &["--release", "--lto", "thin"])] {
        let program = toolchain().program_with("stacks", &folder().join("release").join(name), options);
        let server = Server::start(&program, &[("RT_CORES", "1")]);
        let answer = Client::connect(server.address).get("/");
        assert_eq!((answer.status, answer.body.lines().next()), (500, Some("RangeError: no user 3")), "{name}");
        let own = answer.body.lines().filter_map(|line| line.strip_prefix("    at "));
        let own: Vec<&str> = own.filter(|line| line.contains("src/main.ts:")).collect();
        let expected = [
            "check (src/main.ts:5:11)",
            "<anonymous> (src/main.ts:12:27)",
            "load (src/main.ts:12:14)",
            "async fetch (src/main.ts:18:21)",
        ];
        assert_eq!(own, expected, "{name}: {}", answer.body);
    }
}

// covers 052/FR-007
#[test]
fn the_profile_of_a_run_guides_the_next_build() {
    let measured = hello("measured", &["--release", "--pgo-generate"]);
    let profile = folder().join("release/hello.profraw");
    let _ = fs::remove_file(&profile);
    let place = profile.to_str().expect("a text");
    let server = Server::start(&measured, &[("RT_CORES", "2"), ("LLVM_PROFILE_FILE", place)]);
    let mut client = Client::connect(server.address);
    for _ in 0..PROFILED {
        assert_eq!(client.get("/json").status, 200);
    }
    assert_eq!(server.stop().code, Some(0));
    assert!(fs::metadata(&profile).expect("the profile").len() > 0);
    check(&hello("guided", &["--release", "--pgo", place]), "guided");
}
