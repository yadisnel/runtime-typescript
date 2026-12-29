//! `rt dev` up to the start of the program (041 FR-005). The real programs run on Linux, in `e2e/`.

use std::fs;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, ChildStderr, Command, Stdio};
use std::time::{Duration, Instant};

use rt_cli::dev::changes::Changes;
use rt_std_http::dev::SOCKET_LINE;
use rt_std_http::ws::{Conn, Event, Settings, Side};

mod support;

use support::{MANIFEST, Project, Ran};

const LONG: Duration = Duration::from_secs(20);

struct Dev {
    child: Child,
    errors: BufReader<ChildStderr>,
    sockets: PathBuf,
}

impl Dev {
    fn new(project: &Project) -> Self {
        let sockets = project.0.join("s");
        fs::create_dir_all(&sockets).expect("a folder");
        let mut command = Command::new(env!("CARGO_BIN_EXE_rt"));
        command.args(["dev", "--color", "never"]).current_dir(&project.0).env("TMPDIR", &sockets);
        command.env("XDG_CACHE_HOME", project.0.join("user-cache"));
        let mut child = command.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().expect("rt runs");
        let errors = BufReader::new(child.stderr.take().expect("its errors"));
        let sockets = sockets.join(format!("rt-dev-{}", child.id()));
        Self { child, errors, sockets }
    }

    /// What it prints up to the line that says that it waits.
    fn next(&mut self) -> String {
        let mut text = String::new();
        while !text.ends_with("waiting for changes\n") {
            assert!(self.errors.read_line(&mut text).expect("read") > 0, "rt ended: {text}");
        }
        text
    }
}

impl Drop for Dev {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The texts that a page gets, one after another.
fn page(dev: &Dev) -> impl FnMut() -> String + use<> {
    let mut stream = UnixStream::connect(dev.sockets.join("hub")).expect("rt dev answers");
    stream.set_read_timeout(Some(LONG)).expect("a time");
    stream.write_all(SOCKET_LINE.as_bytes()).expect("written");
    let settings = Settings { side: Side::Client(|| [0; 4]), compress: false, max_message: 1 << 20 };
    let mut protocol = Conn::new(settings);
    let mut events = Vec::new();
    move || {
        let mut buffer = [0; 4096];
        while events.is_empty() {
            let length = stream.read(&mut buffer).expect("read");
            assert!(length > 0, "it ended");
            events = protocol.feed(&buffer[..length]);
        }
        match events.remove(0) {
            Event::Text(text) => text,
            other => panic!("not a text: {other:?}"),
        }
    }
}

#[test]
fn the_address_is_a_number() {
    let error = "error: `--host` is an address, such as `0.0.0.0`, not `localhost`\n\nSee `rt help dev`.\n";
    assert_eq!(Project::app(&[]).rt("dev --host localhost"), Ran::new(2, "", error));
}

#[test]
fn an_error_goes_to_the_terminal_and_to_the_pages() {
    let project = Project::app(&[("src/main.ts", "export const n: number = \"one\";\n")]);
    let mut dev = Dev::new(&project);
    assert!(dev.next().contains("src/main.ts:1:14"));
    let mut next = page(&dev);
    assert_eq!(next(), r#"{"type":"ready","build":null}"#);
    let error = next();
    assert!(error.starts_with(r#"{"type":"error","diagnostics":[{"code":"#), "{error}");
    assert!(error.contains(r#""frame":"error["#) && error.contains("src/main.ts:1:14"), "{error}");
    project.write("src/main.ts", b"export const n: string = 1;\n");
    assert!(dev.next().contains("src/main.ts:1:14"));
    assert_eq!(next(), r#"{"type":"building"}"#);
    assert!(next().contains("frame"));
    project.write("rt.toml", b"[package]\nname = 3\n");
    assert!(dev.next().contains("project::manifest"));
    assert_eq!(next(), r#"{"type":"building"}"#);
    assert!(next().contains("project::manifest"));
}

#[test]
fn it_ends_when_the_project_is_gone() {
    let project = Project::app(&[("src/main.ts", "export const n: number = \"one\";\n")]);
    let mut dev = Dev::new(&project);
    dev.next();
    fs::remove_file(project.0.join("rt.toml")).expect("removed");
    assert_eq!(dev.child.wait().expect("it ends").code(), Some(78));
    assert!(!dev.sockets.exists());
}

#[test]
fn the_changes_of_an_application_are_told_with_their_paths() {
    let project = Project::new(&[("src/a.ts", "1"), ("rt.toml", MANIFEST), ("notes.md", "1")]);
    let mut changes = Changes::new(vec![project.0.clone()]);
    let mut next = || {
        let start = Instant::now();
        loop {
            let found = changes.wait(Duration::from_millis(50));
            if !found.is_empty() || start.elapsed() > LONG {
                let names =
                    found.iter().map(|path| path.strip_prefix(&project.0).expect("inside").display().to_string());
                return names.collect::<Vec<_>>();
            }
        }
    };
    for path in ["src/a.ts", "assets/deep/logo.svg", "src/page.css", "migrations/0001_a.up.sql", "rt.toml"] {
        project.write("notes.md", b"another text");
        project.write(path, b"another text");
        assert_eq!(next(), [path]);
    }
    fs::remove_file(project.0.join("src/a.ts")).expect("removed");
    assert_eq!(next(), ["src/a.ts"]);
    // The folders of a manifest change, and what was seen stays seen.
    project.write("lib/b.ts", b"1");
    let mut changes = Changes::new(vec![project.0.join("src")]).within(vec![project.0.join("lib")]);
    assert_eq!(changes.look(), [project.0.join("lib/b.ts"), project.0.join("src/page.css")]);
    assert!(changes.within(vec![project.0.join("lib")]).look().is_empty());
}
