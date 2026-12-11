//! Signals (002 FR-016): the first `SIGTERM` or `SIGINT` starts a graceful shutdown on every core (the shutdown hooks
//! run and the listeners stop, so the program's accept loops end), a second one ends the process with code 130,
//! `SIGHUP` runs the reload hooks, and `SIGPIPE` is ignored. One engine per process: each case runs this program again
//! with `RT_SIGNALS_CASE` naming it (`harness = false`); the signals come from `kill(1)`.

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::io::{Read, Write};
use std::net::SocketAddr;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use rt_runtime::{CoreId, ListenOptions, Runtime, Steer, listen, signals};

const CASE_VAR: &str = "RT_SIGNALS_CASE";
const PORT_VAR: &str = "RT_SIGNALS_PORT";

static SHUTDOWNS: AtomicU32 = AtomicU32::new(0);
static RELOADS: AtomicU32 = AtomicU32::new(0);

fn on_shutdown() {
    SHUTDOWNS.fetch_add(1, Ordering::SeqCst);
}

fn on_reload() {
    RELOADS.fetch_add(1, Ordering::SeqCst);
    println!("reloaded");
}

/// Accepts until the listener stops, then returns 0.
async fn serve(address: SocketAddr) -> i32 {
    let options = ListenOptions { steer: Steer::Hash, ..ListenOptions::default() };
    let Ok(listener) = listen(address, options) else {
        return 2;
    };
    while listener.accept().await.is_ok() {}
    0
}

fn run_case(name: &str) -> i32 {
    let port: u16 = std::env::var(PORT_VAR).ok().and_then(|p| p.parse().ok()).expect(PORT_VAR);
    let address: SocketAddr = format!("127.0.0.1:{port}").parse().expect("address");
    // A write to a socket whose peer is gone fails with EPIPE instead of killing the process.
    let (mut writer, reader) = UnixStream::pair().expect("pair");
    drop(reader);
    if writer.write_all(b"x").is_ok() {
        return 5;
    }
    signals::on_shutdown(on_shutdown);
    signals::on_reload(on_reload);
    let runtime = Runtime::builder().cores(2).memory_per_core(256 << 20).build().expect("build");
    match name {
        "graceful" => {
            println!("ready");
            let code = runtime.run(move |_: CoreId| serve(address));
            println!("shutdowns {}", SHUTDOWNS.load(Ordering::SeqCst));
            code
        }
        // The cores ignore the shutdown: only the second signal ends the process.
        "stubborn" => {
            println!("ready");
            runtime.run(|_: CoreId| async {
                loop {
                    let _ = rt_engine::engine::core::sleep::sleep_steady(Duration::from_millis(10)).await;
                }
            })
        }
        _ => 100,
    }
}

fn spawn(case: &str, port: u16) -> Child {
    Command::new(std::env::current_exe().expect("this program"))
        .env(CASE_VAR, case)
        .env(PORT_VAR, port.to_string())
        .stdout(Stdio::piped())
        .spawn()
        .expect("starts")
}

fn signal(child: &Child, name: &str) {
    let status = Command::new("kill").args(["-s", name, &child.id().to_string()]).status().expect("kill runs");
    assert!(status.success(), "kill -s {name}");
}

/// Waits until the child's listener answers on `port`, so that its cores run.
fn wait_until_serving(port: u16) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The child's exit code and output, waiting up to ten seconds.
fn finish(mut child: Child) -> (Option<i32>, String) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().expect("wait").is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    if child.try_wait().expect("wait").is_none() {
        let _ = child.kill();
    }
    let status = child.wait().expect("wait");
    let mut out = String::new();
    let _ = child.stdout.take().expect("stdout").read_to_string(&mut out);
    (status.code(), out)
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a port").port()
}

fn run_all() -> i32 {
    let mut failures = Vec::new();
    // SIGHUP reloads; SIGTERM then shuts down gracefully on both cores.
    let port = free_port();
    let child = spawn("graceful", port);
    wait_until_serving(port);
    signal(&child, "HUP");
    std::thread::sleep(Duration::from_millis(200));
    signal(&child, "TERM");
    let (code, out) = finish(child);
    if code != Some(0) || !out.contains("reloaded") || !out.contains("shutdowns 2") {
        failures.push(format!("graceful: {code:?}, output {out:?}"));
    }
    // SIGINT starts the same shutdown.
    let port = free_port();
    let child = spawn("graceful", port);
    wait_until_serving(port);
    signal(&child, "INT");
    let (code, out) = finish(child);
    if code != Some(0) || !out.contains("shutdowns 2") {
        failures.push(format!("interrupt: {code:?}, output {out:?}"));
    }
    // A second signal ends a process that does not stop.
    let port = free_port();
    let child = spawn("stubborn", port);
    std::thread::sleep(Duration::from_millis(500));
    signal(&child, "TERM");
    std::thread::sleep(Duration::from_millis(200));
    signal(&child, "TERM");
    let (code, out) = finish(child);
    if code != Some(130) {
        failures.push(format!("second signal: {code:?}, output {out:?}"));
    }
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
