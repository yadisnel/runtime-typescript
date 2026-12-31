//! `passkey` with a browser: an island registers a passkey in a virtual authenticator of Chromium and signs in with it,
//! with the options that the program gives and the answers that it checks.

#![cfg(target_os = "linux")]

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use rt_e2e::browser::shown;
use rt_e2e::server::{Server, free_port};
use rt_e2e::toolchain::Toolchain;
use rt_json_core::Value;

/// Chromium reads its protocol from the descriptor 3 and writes it to the 4, which here are the pipes of the process.
const START: &str = "exec chromium \"$@\" 3<&0 4>&1 >/dev/null";
const FLAGS: [&str; 7] = [
    "--headless=new",
    "--remote-debugging-pipe",
    "--no-sandbox",
    "--no-first-run",
    "--disable-gpu",
    "--disable-dev-shm-usage",
    "about:blank",
];
/// One of the device, which verifies the person and keeps the passkeys.
const AUTHENTICATOR: &str = concat!(
    r#"{"options":{"protocol":"ctap2","transport":"internal","hasResidentKey":true,"hasUserVerification":true,"#,
    r#""isUserVerified":true,"automaticPresenceSimulation":true}}"#
);

/// Chromium with its protocol.
struct DevTools {
    process: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    last: u64,
    /// The member with the session of the page, once there is one.
    session: String,
}

impl DevTools {
    /// Opens a page without an address, with a profile of its own in `folder`.
    fn open(folder: &Path) -> Self {
        let profile = format!("--user-data-dir={}", folder.display());
        let mut command = Command::new("sh");
        command.args(["-c", START, "sh", &profile]).args(FLAGS);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut process = command.spawn().expect("the browser runs");
        let input = process.stdin.take().expect("its input");
        let output = BufReader::new(process.stdout.take().expect("its output"));
        let mut tools = Self { process, input, output, last: 0, session: String::new() };
        let page = tools.send("Target.createTarget", r#"{"url":"about:blank"}"#);
        let target = text_of(&page, "targetId");
        let attached = tools.send("Target.attachToTarget", &format!(r#"{{"targetId":"{target}","flatten":true}}"#));
        tools.session = format!(r#""sessionId":"{}","#, text_of(&attached, "sessionId"));
        tools
    }

    /// Sends a command, and gives its result.
    fn send(&mut self, method: &str, params: &str) -> Value {
        self.last += 1;
        let (id, session) = (self.last, &self.session);
        let message = format!("{{\"id\":{id},{session}\"method\":\"{method}\",\"params\":{params}}}\0");
        self.input.write_all(message.as_bytes()).expect("the browser reads");
        loop {
            let mut answer = Vec::new();
            self.output.read_until(0, &mut answer).expect("the browser answers");
            assert_eq!(answer.pop(), Some(0), "{method}: the browser ended");
            let answer = rt_json_core::parse(&answer).expect("a message in JSON");
            if answer.get("id").and_then(Value::as_u64) == Some(id) {
                return answer.get("result").unwrap_or_else(|| panic!("{method}: {answer:?}")).clone();
            }
        }
    }
}

impl Drop for DevTools {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn text_of(value: &Value, name: &str) -> String {
    value.get(name).and_then(Value::as_str).unwrap_or_else(|| panic!("no `{name}` in {value:?}")).to_owned()
}

#[test]
fn an_island_registers_a_passkey_and_signs_in_with_it() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("passkeys");
    let _ = std::fs::remove_dir_all(&place);
    let program = Toolchain::install(&place).program("passkeys", &place);
    let port = free_port();
    let origin = format!("http://localhost:{port}");
    // The questions are in the memory of the process, which both cores share.
    let variables = [("RT_CORES", "2"), ("RT_SECRET", "a secret that only this test has"), ("ORIGIN", origin.as_str())];
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let server = Server::run_on(&mut Command::new(&program), &variables, address);
    let mut browser = DevTools::open(&place.join("profile"));
    browser.send("WebAuthn.enable", "{}");
    browser.send("WebAuthn.addVirtualAuthenticator", AUTHENTICATOR);
    browser.send("Page.navigate", &format!(r#"{{"url":"{origin}/"}}"#));
    let seen = shown(server.address, |seen| seen.ends_with("end"));
    let lines: Vec<&str> = seen.lines().collect();
    assert_eq!(
        lines,
        [
            "registered: ES256 internal",
            "the same answer again: ERR_PASSKEY_CEREMONY",
            "a second passkey of the person: ES256 internal",
            "signed in: the first one",
            "the one before: AbortError",
            "an answer to another question: ERR_PASSKEY_CEREMONY",
            "end",
        ]
    );
}

#[test]
fn a_program_that_does_not_say_its_origin_does_not_start() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("passkeys-origin");
    let _ = std::fs::remove_dir_all(&place);
    let program = Toolchain::install(&place).program("passkeys", &place);
    for (origin, why) in
        [("", "`origin` is empty"), ("http://shop.example", "passkeys need HTTPS outside of localhost")]
    {
        let mut command = Command::new(&program);
        command.env_clear().env("PORT", free_port().to_string()).env("ORIGIN", origin);
        let ended = command.output().expect("the program runs");
        let errors = String::from_utf8_lossy(&ended.stderr);
        assert!(!ended.status.success(), "{origin:?}: {errors}");
        assert!(errors.contains(why), "{origin:?}: {errors}");
    }
}
