//! Listeners (002 FR-010, FR-012, contract api-rt-runtime.md): every core listens on the same address with its own
//! socket, an accepted connection has `TCP_NODELAY` and stays on the core that accepted it, and a listener on `[::]`
//! takes IPv4 clients too. One engine per process: each case runs this program again with `RT_LISTEN_CASE` naming it
//! (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::future::{Future as _, poll_fn};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream as StdTcpStream};
use std::pin::pin;
use std::process::Command;
use std::time::Duration;

use rt_runtime::{Alarm, CoreId, ListenOptions, Runtime, Steer, TcpStream, core_id, listen};

const CASE_VAR: &str = "RT_LISTEN_CASE";
const PORT_VAR: &str = "RT_LISTEN_PORT";
const CONNECTIONS: usize = 40;
/// How long the server waits for a client that says `wait`.
const LIMIT: Duration = Duration::from_millis(50);

/// How many bytes come before an alarm rings, which stops the read that waits.
async fn read_until_the_alarm(stream: &mut TcpStream) -> io::Result<usize> {
    let (mut reader, _writer, stopper) = stream.split();
    let mut alarm = Alarm::default();
    // Only the last limit counts.
    alarm.set(Duration::from_secs(3600));
    alarm.set(LIMIT);
    let mut reading = pin!(reader.read());
    poll_fn(|context| {
        if alarm.poll_rung(context).is_ready() {
            stopper.stop_reading();
        }
        reading.as_mut().poll(context)
    })
    .await
    .map(|bytes| bytes.len())
}

/// Serves connections on this core until one says `stop`: each gets `<core at accept> <core after an await>
/// <nodelay>`.
async fn serve(address: SocketAddr) -> i32 {
    // The kernel's hash spreads the connections, so that every core gets some; `tests/steer_linux.rs` checks the
    // steering by CPU.
    let options = ListenOptions { steer: Steer::Hash, ..ListenOptions::default() };
    let listener = match listen(address, options) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("listen: {e}");
            return 2;
        }
    };
    loop {
        let Ok((mut stream, _peer)) = listener.accept().await else {
            return 3;
        };
        let accepted_on = core_id();
        let Ok(request) = stream.read().await else {
            return 4;
        };
        if request.starts_with(b"stop") {
            return 0;
        }
        if request.starts_with(b"wait") {
            // The client sends nothing more and leaves its side open.
            let rest = read_until_the_alarm(&mut stream).await;
            let _ = stream.write_all(format!("{rest:?}").as_bytes()).await;
            let _ = stream.close().await;
            continue;
        }
        // An await between accepting and answering: the connection is still served by the same core.
        let _ = rt_engine::engine::core::sleep::sleep_steady(Duration::from_millis(1)).await;
        let nodelay = stream.nodelay().unwrap_or(false);
        let reply = format!("{} {} {nodelay}", accepted_on.0, core_id().0);
        if stream.write_all(reply.as_bytes()).await.is_err() {
            return 5;
        }
        let _ = stream.close().await;
    }
}

fn run_case(name: &str) -> i32 {
    let port: u16 = std::env::var(PORT_VAR).ok().and_then(|p| p.parse().ok()).expect("RT_LISTEN_PORT");
    let host = if name == "dual_stack" { "[::]" } else { "127.0.0.1" };
    let address: SocketAddr = format!("{host}:{port}").parse().expect("address");
    let cores = if name == "dual_stack" { 1 } else { 2 };
    Runtime::builder()
        .cores(cores)
        .memory_per_core(256 << 20)
        .build()
        .expect("build")
        .run(move |_: CoreId| serve(address))
}

/// Connects to `port`, sends `message`, and returns the reply.
fn ask(port: u16, message: &str) -> Option<String> {
    let mut stream = StdTcpStream::connect(("127.0.0.1", port)).ok()?;
    stream.write_all(message.as_bytes()).ok()?;
    if message == "stop" {
        return Some(String::new());
    }
    let mut reply = String::new();
    stream.read_to_string(&mut reply).ok()?;
    Some(reply)
}

/// Runs case `name` as a child and drives it as a client; returns the failures.
fn drive(name: &str, connections: usize) -> Vec<String> {
    let exe = std::env::current_exe().expect("this program");
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a free port").port();
    let mut child = Command::new(&exe).env(CASE_VAR, name).env(PORT_VAR, port.to_string()).spawn().expect("starts");
    let mut failures = Vec::new();
    let mut cores_seen = std::collections::BTreeSet::new();
    let mut answered = 0;
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while answered < connections && std::time::Instant::now() < deadline {
        let Some(reply) = ask(port, "hello") else {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        answered += 1;
        let words: Vec<&str> = reply.split(' ').collect();
        if words.len() != 3 || words[0] != words[1] || words[2] != "true" {
            failures.push(format!("{name}: reply `{reply}`"));
        }
        cores_seen.insert(words[0].to_owned());
    }
    if answered < connections {
        failures.push(format!("{name}: {answered} of {connections} connections answered"));
    }
    if name == "per_core" && cores_seen.len() != 2 {
        failures.push(format!("{name}: connections reached the cores {cores_seen:?}"));
    }
    match ask(port, "wait") {
        Some(reply) if reply == "Ok(0)" => {}
        other => failures.push(format!("{name}: a read with a limit gave {other:?}")),
    }
    // One `stop` per core, repeated until the process ends (the kernel picks the core of each connection).
    while child.try_wait().expect("wait").is_none() && std::time::Instant::now() < deadline {
        let _ = ask(port, "stop");
        std::thread::sleep(Duration::from_millis(10));
    }
    match child.try_wait().expect("wait") {
        Some(status) if status.success() => {}
        Some(status) => failures.push(format!("{name}: {status}")),
        None => {
            let _ = child.kill();
            failures.push(format!("{name}: did not stop"));
        }
    }
    failures
}

/// Every case, driven as a client; their failures.
fn run_all() -> i32 {
    let mut failures = drive("per_core", CONNECTIONS);
    failures.extend(drive("dual_stack", 5));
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
