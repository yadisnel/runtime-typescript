//! The stacks of the errors in the executables that `rt build` makes (005 story 4).

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// The function and the place of each line of the program in `stack`, without those of the standard library.
fn frames(stack: &str) -> Vec<&str> {
    let lines = stack.lines().filter_map(|line| line.strip_prefix("    at "));
    lines.filter(|line| line.contains("src/main.ts:")).collect()
}

// covers 005/FR-008, 005/FR-009
#[test]
fn a_stack_has_the_lines_of_the_program_with_and_without_debugging_information() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    for (name, options) in
        [("whole", &[][..]), ("release", &["--release"]), ("stripped", &["--strip"]), ("split", &["--split-debuginfo"])]
    {
        let program = toolchain.program_with("stacks", &folder.join("stacks").join(name), options);
        let server = Server::start(&program, &[("RT_CORES", "1")]);
        let answer = Client::connect(server.address).get("/");
        assert_eq!((answer.status, answer.body.lines().next()), (500, Some("RangeError: no user 3")), "{name}");
        let expected = [
            "check (src/main.ts:5:11)",
            "<anonymous> (src/main.ts:12:26)",
            "load (src/main.ts:12:14)",
            "async fetch (src/main.ts:18:21)",
        ];
        assert_eq!(frames(&answer.body), expected, "{name}: {}", answer.body);
        assert_eq!(server.stop().code, Some(0), "{name}");
    }
}
