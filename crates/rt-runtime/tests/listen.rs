//! Listeners (contract api-rt-runtime.md): every core listens on the same address with its own
//! socket, an accepted connection has `TCP_NODELAY` and stays on the core that accepted it, and a listener on `[::]`
//! takes IPv4 clients too. One engine per process: each case runs this program again with `RT_LISTEN_CASE` naming it
//! (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::future::{Future as _, poll_fn};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream as StdTcpStream};
use std::pin::pin;
use std::process::Command;
use std::time::Duration;

use rt_engine::engine::core::reactor::make_socket;
use rt_engine::engine::net::api::Transport;
use rt_engine::engine::net::socket_defs::{Ipv4Addr, SocketAddress};
use rt_runtime::{Alarm, CoreId, ListenOptions, Runtime, Steer, TcpStream, core_id, listen};

const CASE_VAR: &str = "RT_LISTEN_CASE";
const PORT_VAR: &str = "RT_LISTEN_PORT";
/// The case that needs no client.
const PARTS: &str = "parts";
const CONNECTIONS: usize = 40;
/// How long the server waits for a client that says `wait`.
const LIMIT: Duration = Duration::from_millis(50);
/// How much a server writes to a client that does not read.
const UNREAD: usize = 64 << 20;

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

/// What a write gives when nobody reads it and an alarm ends it, and the write after it.
async fn write_until_the_alarm(stream: &mut TcpStream) -> [io::Result<()>; 2] {
    // More than what the buffers of both sides of the connection hold.
    let bytes = vec![0; UNREAD];
    let (_reader, mut writer, stopper) = stream.split();
    let mut alarm = Alarm::default();
    alarm.set(LIMIT);
    let first = {
        let mut writing = pin!(writer.write_all(&bytes));
        poll_fn(|context| {
            if alarm.poll_rung(context).is_ready() {
                stopper.stop_writing();
            }
            writing.as_mut().poll(context)
        })
        .await
    };
    [first, writer.write_all(b"more").await]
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

/// A connection to `address` on a socket that the engine makes.
async fn connect(address: SocketAddr) -> TcpStream {
    let to = SocketAddress::from_ipv4_addr(Ipv4Addr::from_string(&address.to_string()).expect("an address"));
    let mut socket = make_socket();
    let connecting = socket.connect(to, SocketAddress::default(), Transport::TCP);
    TcpStream::over(connecting.await.expect("connects"))
}

/// Uses the two directions of a connection apart, on a socket that the engine connected, and closes the listener under an
/// `accept` that waits.
async fn use_parts() -> i32 {
    let listener = listen(SocketAddr::from(([127, 0, 0, 1], 0)), ListenOptions::default()).expect("listens");
    let address = listener.local_address().expect("an address");
    assert!(address.port() != 0 && address.ip().is_loopback(), "{address}");

    let mut client = connect(address).await;
    let (accepted, _) = listener.accept().await.expect("accepts");
    let (server, mut input, mut output) = accepted.into_parts();
    client.write_all(b"ping").await.expect("writes");
    assert_eq!(input.read().await.expect("reads").as_slice(), b"ping");
    output.write(b"pong").await.expect("writes");
    output.flush().await.expect("flushes");
    assert_eq!(client.read().await.expect("reads"), b"pong");
    assert!(server.borrow().get_nodelay().expect("an option"));
    client.close().await.expect("closes");
    assert!(input.read().await.expect("the end").as_slice().is_empty());
    output.close().await.expect("closes");
    input.close().await.expect("closes");

    let forgotten = listen(SocketAddr::from(([127, 0, 0, 1], 0)), ListenOptions::default()).expect("listens");
    let nobody = forgotten.local_address().expect("an address");
    assert!(StdTcpStream::connect(nobody).is_ok());
    drop(forgotten);
    let refused = StdTcpStream::connect(nobody).expect_err("nobody listens there").kind();
    assert_eq!(refused, ErrorKind::ConnectionRefused);

    let _silent = connect(address).await;
    let (mut unread, _) = listener.accept().await.expect("accepts");
    assert!(write_until_the_alarm(&mut unread).await.iter().all(io::Result::is_err));

    let mut waiting = pin!(listener.accept());
    let first = poll_fn(|context| std::task::Poll::Ready(waiting.as_mut().poll(context).is_pending())).await;
    assert!(first, "nobody connects");
    listener.close();
    for refused in [waiting.await, listener.accept().await] {
        assert_eq!(refused.err().map(|e| e.kind()), Some(ErrorKind::ConnectionAborted));
    }
    0
}

fn run_case(name: &str) -> i32 {
    if name == PARTS {
        return Runtime::builder()
            .cores(1)
            .memory_per_core(256 << 20)
            .build()
            .expect("build")
            .run(|_: CoreId| use_parts());
    }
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
    let exe = std::env::current_exe().expect("this program");
    let parts = Command::new(exe).env(CASE_VAR, PARTS).status().expect("starts");
    if !parts.success() {
        failures.push(format!("{PARTS}: {parts}"));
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
