//! The handover of listeners between two processes (002 FR-013): the old process serves its listening descriptors at a
//! path, the new one takes them by name and serves on the same port, the old one stops accepting on every core and
//! ends, and no connection fails during the switch. A stale socket file is reused, a path another process serves is
//! refused, and a malformed message is answered with an error. One engine per process: each case runs this program
//! again with `RT_HANDOVER_CASE` naming it (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream as StdTcpStream};
use std::os::fd::AsFd;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use rt_engine::engine::net::fd_passing::send_fds;
use rt_runtime::{CoreId, ListenOptions, Runtime, handover_listen, handover_take, listen};

const CASE_VAR: &str = "RT_HANDOVER_CASE";
const PORT_VAR: &str = "RT_HANDOVER_PORT";
const PATH_VAR: &str = "RT_HANDOVER_PATH";

/// Serves `http` on this core, answering each connection with `<who> <core>`, until `accept` fails (the old process
/// after the handover) or a connection says `stop`.
async fn serve(address: SocketAddr, who: &'static str) -> i32 {
    let options = ListenOptions { name: Some("http".into()), ..ListenOptions::default() };
    let Ok(listener) = listen(address, options) else {
        return 2;
    };
    while let Ok((mut stream, _)) = listener.accept().await {
        let request = stream.read().await.unwrap_or_default();
        if request.starts_with(b"stop") {
            return 0;
        }
        let reply = format!("{who} {}", rt_runtime::core_id().0);
        let _ = stream.write_all(reply.as_bytes()).await;
        let _ = stream.close().await;
    }
    0
}

fn run_case(name: &str) -> i32 {
    let port: u16 = std::env::var(PORT_VAR).ok().and_then(|p| p.parse().ok()).expect(PORT_VAR);
    let path = PathBuf::from(std::env::var(PATH_VAR).expect(PATH_VAR));
    let address: SocketAddr = format!("127.0.0.1:{port}").parse().expect("address");
    let runtime = Runtime::builder().cores(2).memory_per_core(256 << 20).build().expect("build");
    match name {
        "old" => {
            let server = handover_listen(&path).expect("serve the handover");
            let code = runtime.run(move |_: CoreId| serve(address, "old"));
            // The successor took the listeners before the cores stopped accepting.
            let taken = server.wait().expect("handed over");
            i32::from(code != 0 || taken.len() != 2)
        }
        "new" => {
            let taken = handover_take(&path).expect("take the listeners");
            assert!(taken.iter().all(|e| e.name == "http" && e.address == address), "{taken:?}");
            runtime.run(move |_: CoreId| serve(address, "new"))
        }
        _ => 100,
    }
}

/// The first word of the answer to a connection to `port`, or what went wrong.
fn who_answers(port: u16) -> Result<String, String> {
    let mut stream = StdTcpStream::connect(("127.0.0.1", port)).map_err(|e| format!("connect: {e}"))?;
    stream.write_all(b"who").map_err(|e| format!("write: {e}"))?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply).map_err(|e| format!("read: {e}"))?;
    reply.split(' ').next().filter(|w| !w.is_empty()).map(str::to_owned).ok_or_else(|| "an empty reply".to_owned())
}

fn spawn(case: &str, port: u16, path: &Path) -> Child {
    Command::new(std::env::current_exe().expect("this program"))
        .env(CASE_VAR, case)
        .env(PORT_VAR, port.to_string())
        .env(PATH_VAR, path)
        .spawn()
        .expect("starts")
}

/// Waits for `child` to end, up to `limit`; whether it ended with code 0.
fn ended_well(child: &mut Child, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait().expect("wait") {
            return status.success();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    false
}

fn temp_path(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rt-handover-{tag}-{}.sock", std::process::id()))
}

/// The switch from an old process to a new one under a steady stream of connections.
fn switch() -> Vec<String> {
    let mut failures = Vec::new();
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a port").port();
    let path = temp_path("switch");
    let mut old = spawn("old", port, &path);
    let deadline = Instant::now() + Duration::from_secs(10);
    while who_answers(port).as_deref() != Ok("old") && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut new = spawn("new", port, &path);
    let (mut olds, mut news, mut failed) = (0, 0, Vec::new());
    while news < 50 && Instant::now() < deadline + Duration::from_secs(10) {
        match who_answers(port) {
            Ok(who) if who == "old" => olds += 1,
            Ok(who) if who == "new" => news += 1,
            Ok(other) => failed.push(format!("answered `{other}`")),
            Err(e) => failed.push(format!("{e}, after {olds} old and {news} new answers")),
        }
    }
    if !failed.is_empty() || news < 50 {
        failures.push(format!("switch: {olds} old, {news} new, failed {failed:?}"));
    }
    if !ended_well(&mut old, Duration::from_secs(10)) {
        failures.push("switch: the old process did not end with code 0".to_owned());
    }
    if path.exists() {
        failures.push("switch: the handover socket file is still there".to_owned());
    }
    // Every core of the new process took its descriptor and serves until it is told to stop.
    let stopped = Instant::now() + Duration::from_secs(10);
    while new.try_wait().expect("wait").is_none() && Instant::now() < stopped {
        if let Ok(mut s) = StdTcpStream::connect(("127.0.0.1", port)) {
            let _ = s.write_all(b"stop");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if !ended_well(&mut new, Duration::from_secs(1)) {
        failures.push("switch: the new process did not end with code 0".to_owned());
    }
    failures
}

/// A stale socket file is reused, and a path another process serves is refused.
fn paths() -> Vec<String> {
    let mut failures = Vec::new();
    let stale = temp_path("stale");
    drop(UnixListener::bind(&stale).expect("a socket file nobody serves"));
    match handover_listen(&stale) {
        Ok(server) => {
            if server.path() != stale {
                failures.push("stale: another path".to_owned());
            }
        }
        Err(e) => failures.push(format!("stale: {e}")),
    }
    let busy = temp_path("busy");
    let _held = UnixListener::bind(&busy).expect("a served socket");
    match handover_listen(&busy) {
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {}
        other => failures.push(format!("busy: {other:?}")),
    }
    let _ = std::fs::remove_file(&busy);
    failures
}

/// A predecessor whose message names fewer listeners than it sends descriptors gets an error answer.
fn malformed() -> Vec<String> {
    let path = temp_path("malformed");
    let listener = UnixListener::bind(&path).expect("bind");
    let predecessor = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("accept");
        let file = std::fs::File::open("/dev/null").expect("/dev/null");
        send_fds(&stream, b"http\t127.0.0.1:1\n", &[file.as_fd(), file.as_fd()]).expect("send");
        let mut reply = String::new();
        (&stream).read_to_string(&mut reply).expect("reply");
        reply
    });
    let taken = handover_take(&path);
    let reply = predecessor.join().expect("predecessor");
    let _ = std::fs::remove_file(&path);
    let mut failures = Vec::new();
    if taken.is_ok() || reply != "error 1 names for 2 descriptors\n" {
        failures.push(format!("malformed: {taken:?}, reply {reply:?}"));
    }
    if handover_take(&temp_path("nobody")).is_ok() {
        failures.push("a path nobody serves was taken".to_owned());
    }
    failures
}

fn run_all() -> i32 {
    let mut failures = switch();
    failures.extend(paths());
    failures.extend(malformed());
    if failures.is_empty() {
        0
    } else {
        eprintln!("failed: {failures:#?}");
        1
    }
}

pub(crate) fn main() {
    let code = match std::env::var(CASE_VAR) {
        Ok(name) => run_case(&name),
        Err(_) => run_all(),
    };
    std::process::exit(code);
}
