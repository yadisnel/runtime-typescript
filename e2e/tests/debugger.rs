//! `gdb` and `lldb` on an executable of `rt build`: they stop at a line of TypeScript and print the variables
//! of the program as it writes them, and stop by themselves at a `debugger`.

#![cfg(target_os = "linux")]

use std::io::Write as _;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::server::free_port;
use rt_e2e::toolchain::{Toolchain, done};

/// How long the program may take to listen under a debugger, which reads its information first.
const PATIENCE: Duration = Duration::from_secs(60);
const STEP: Duration = Duration::from_millis(100);

/// The toolchain, the server that the debuggers stop at a line, and the program that has a `debugger`.
static BUILT: LazyLock<(Toolchain, PathBuf, PathBuf)> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let server = toolchain.program("debugged", &folder.join("debugged"));
    let stops = toolchain.program("stops", &folder.join("debugged"));
    (toolchain, server, stops)
});

/// Asks for `/Ada` once something listens at `port`. The debugger ends the program before it answers.
fn ask(port: u16) {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let start = Instant::now();
    loop {
        if let Ok(mut stream) = std::net::TcpStream::connect(address) {
            let _ = stream.write_all(b"GET /Ada HTTP/1.1\r\nhost: localhost\r\n\r\n");
            // The connection stays open while the program is stopped.
            thread::sleep(PATIENCE);
            return;
        }
        assert!(start.elapsed() < PATIENCE, "the program does not listen");
        thread::sleep(STEP);
    }
}

/// What the debugger of `rt debug` with `options` writes after `commands`, with a request to the server.
fn session(options: &[&str], commands: &str) -> String {
    // It is built before the request starts to wait for it.
    let (program, port) = (&BUILT.1, free_port());
    thread::spawn(move || ask(port));
    debug(program, port, options, commands)
}

/// What the debugger of `rt debug` with `options` writes on `program` after `commands`.
fn debug(program: &Path, port: u16, options: &[&str], commands: &str) -> String {
    let toolchain = &BUILT.0;
    let project = program.ancestors().nth(2).expect("the folder of the project");
    let mut debugger = toolchain
        .rt()
        .arg("debug")
        .args(options)
        .arg(program)
        .current_dir(project)
        .envs([("RT_CORES", "1"), ("PORT", &port.to_string())])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the debugger");
    debugger.stdin.take().expect("its input").write_all(commands.as_bytes()).expect("written");
    let output = debugger.wait_with_output().expect("its output");
    let texts = [output.stdout, output.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    assert!(output.status.success(), "{}\n{}{}", output.status, texts[0], texts[1]);
    // The program writes to a terminal that lldb makes, where a line ends with two characters.
    texts.concat().replace("\r\n", "\n")
}

fn has_all(session: &str, expected: &[&str]) {
    for text in expected {
        assert!(session.contains(text), "`{text}` is not in:\n{session}");
    }
}

#[test]
fn gdb_prints_the_variables_of_a_line_of_typescript() {
    let commands = "set pagination off\nset width 0\nset confirm off\nbreak src/main.ts:12\nrun\nbt 2\np user.name\np user.id\np total\n\
                    p user.tags\np *user\nkill\nquit\n";
    let session = session(&[], commands);
    has_all(
        &session,
        &[
            "src/main.ts::greeting (",
            "at ./src/main.ts:12\n12\t  return `Hello, ${user.name}: ${total}`;",
            "src/main.ts::{init}.fetch (",
            "at ./src/main.ts:19",
            "$1 = \"Ada\"\n",
            "$2 = 4503599627370497\n",
            "$3 = 9007199254740994\n",
            "$4 = string[] of length 2 = {\"a\", \"b\"}\n",
            "id = 4503599627370497, name = \"Ada\", tags = ",
        ],
    );
}

#[test]
fn lldb_prints_the_variables_of_a_line_of_typescript() {
    // A container forbids what lldb does to give the program the same addresses each time.
    let commands = "script lldb.debugger.SetAsync(False)\nsettings set target.disable-aslr false\n\
                    breakpoint set --file src/main.ts --line 12\nrun\nbt 2\nv user->name\nv user->id\nv total\n\
                    v user->tags\nv -P 1 user->tags\nv *user\nprocess kill\nquit\n";
    let session = session(&["--lldb"], commands);
    has_all(
        &session,
        &[
            "src/main.ts::greeting at main.ts:12:",
            "at main.ts:12:",
            "-> 12  \t  return `Hello, ${user.name}: ${total}`;",
            "src/main.ts::{init}.fetch(",
            "at main.ts:19:25",
            "user->name = \"Ada\"\n",
            "user->id = 4503599627370497\n",
            "total = 9007199254740994\n",
            "user->tags = length 2\n",
            "[0] = \"a\"\n",
            "[1] = \"b\"\n",
        ],
    );
}

#[test]
fn gdb_reads_the_type_of_an_object_in_its_header() {
    // The parameter may have an object of any type with the members of the interface.
    let commands = "set pagination off\nset width 0\nset confirm off\nbreak src/main.ts:25\nrun\nbt 1\np *someone\n\
                    p $rt(someone).name\np $rt(someone).tags\nkill\nquit\n";
    let session = session(&[], commands);
    has_all(
        &session,
        &[
            "src/main.ts::depth (",
            "id = 4503599627370497, name = \"Ada\", tags = ",
            "$2 = \"Ada\"\n",
            "$3 = string[] of length 2 = {\"a\", \"b\"}\n",
        ],
    );
}

#[test]
fn lldb_reads_the_type_of_an_object_in_its_header() {
    let commands = "script lldb.debugger.SetAsync(False)\nsettings set target.disable-aslr false\n\
                    breakpoint set --file src/main.ts --line 25\nrun\nbt 1\nv someone->name\nv *someone\n\
                    process kill\nquit\n";
    let session = session(&["--lldb"], commands);
    has_all(
        &session,
        &["src/main.ts::depth", "someone->name = \"Ada\"\n", "id = 4503599627370497\n", "name = \"Ada\"\n"],
    );
}

#[test]
fn gdb_stops_at_a_debugger_statement_and_goes_on() {
    let commands = "set pagination off\nset width 0\nset confirm off\nrun\nbt 1\np total\ncontinue\nquit\n";
    let session = debug(&BUILT.2, free_port(), &[], commands);
    has_all(&session, &["SIGTRAP", "src/main.ts::sum (", "at ./src/main.ts:6", "$1 = 6\n", "the sum is 6\n"]);
}

#[test]
fn lldb_stops_at_a_debugger_statement_and_goes_on() {
    let commands = "script lldb.debugger.SetAsync(False)\nsettings set target.disable-aslr false\n\
                    run\nbt 1\nv total\ncontinue\nquit\n";
    let session = debug(&BUILT.2, free_port(), &["--lldb"], commands);
    has_all(&session, &["SIGTRAP", "src/main.ts::sum", "at main.ts:6", "total = 6\n", "the sum is 6\n"]);
}

#[test]
fn a_debugger_statement_does_nothing_without_a_debugger() {
    let output = done(Command::new(&BUILT.2).env("RT_CORES", "1"));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "the sum is 6\n");
}
