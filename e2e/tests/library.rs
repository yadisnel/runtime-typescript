//! The programs of the standard library that wait for the world, built with `rt build` and run on the engine: the sockets,
//! the files, the clients and the other core are those of the system. Each one says what its `.out` has.

#![cfg(target_os = "linux")]

#[path = "../../crates/rtc-codegen-cranelift/tests/insts/http_server.rs"]
mod http_server;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rt_e2e::toolchain::{Toolchain, done, root};

/// Every core runs the program, and one of them says what it gives.
const MAIN: &str = "import { coreId } from \"rt:core\";
import { run } from \"./program.ts\";

if (coreId() === 0) {
  console.log(await run());
}
";
/// A program that sends something to the core 1 needs two.
const CORES: &str = "2";
/// What `client-settings.ts` says that its project has.
const CLIENT_SETTINGS: &str = "
[http.client]
allow = [\"10.0.0.0/8\", \"127.0.0.0/8\"]
deny = [\"127.0.0.2/32\"]
";

/// Builds the project of a program of the library, with its server when it asks for one.
fn built(toolchain: &Toolchain, program: &str, settings: &str) -> PathBuf {
    let name = program.replace(['/', '_'], "-");
    let project = Path::new(env!("CARGO_TARGET_TMPDIR")).join("library").join(&name);
    let source = fs::read_to_string(source_of(program, "ts")).expect("the program");
    let manifest = format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n{settings}");
    let folder = project.join("src");
    fs::create_dir_all(&folder).expect("the folder of the project");
    fs::write(project.join("rt.toml"), manifest).expect("the manifest");
    fs::write(folder.join("main.ts"), MAIN).expect("the main file");
    fs::write(folder.join("program.ts"), http_server::with_server(source)).expect("the program");
    done(toolchain.rt().arg("build").current_dir(&project));
    project.join("dist").join(name)
}

fn source_of(program: &str, extension: &str) -> PathBuf {
    root().join("crates/rtc-tests/std").join(format!("{program}.{extension}"))
}

/// Runs each program, and says all that differ.
fn check(programs: &[(&str, &str)]) {
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let mut wrong = Vec::new();
    for (program, settings) in programs {
        let executable = built(&toolchain, program, settings);
        // A proxy of the machine is not for the servers of the test.
        let output = done(Command::new(&executable).env_clear().env("RT_CORES", CORES));
        let given = String::from_utf8_lossy(&output.stdout).into_owned();
        let expected = fs::read_to_string(source_of(program, "out")).expect("what the program says");
        if given.trim_end() != expected.trim_end() {
            wrong.push(format!("{program}\n--- expected\n{expected}\n--- given\n{given}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One test runs all of them: the server counts the requests of its process, and each program finds it new.
#[test]
fn the_programs_of_the_library_say_the_same_on_the_engine() {
    check(&[
        ("auth/codes", ""),
        ("auth/passkey-attacks", ""),
        ("auth/passwords", ""),
        ("auth/sessions", ""),
        ("collections/cores", ""),
        ("fs/files", ""),
        ("fs/limits", ""),
        ("fs/options", ""),
        ("fs/stat", ""),
        ("net/sockets", ""),
        ("http/client", ""),
        ("http/client-bodies", ""),
        ("http/client-settings", CLIENT_SETTINGS),
        ("http/client-ssrf", ""),
        ("sse/client", ""),
        ("sse/event_source", ""),
        ("sql/files", ""),
        ("ws/client", ""),
        ("ws/websocket", ""),
    ]);
}
