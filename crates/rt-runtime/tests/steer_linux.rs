//! Steering on Linux (002 FR-011): with `steer = cpu` a connection goes to the core whose CPU received it, which on
//! loopback is the client's CPU; with `steer = hash` the kernel's hash spreads 10,000 connections over the cores. One
//! engine per process: each case runs this program again with `RT_STEER_CASE` naming it (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream as StdTcpStream};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use rt_engine::engine::core::posix::{get_current_cpuset, pin_this_thread};
use rt_runtime::{CoreId, ListenOptions, Runtime, Steer, core_id, listen};

const CASE_VAR: &str = "RT_STEER_CASE";
const PORT_VAR: &str = "RT_STEER_PORT";
const HASHED: usize = 10_000;

/// Answers each connection with the core that accepted it, until one says `stop`.
async fn serve(address: SocketAddr, steer: Steer) -> i32 {
    let Ok(listener) = listen(address, ListenOptions { steer, ..ListenOptions::default() }) else {
        return 2;
    };
    loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            return 3;
        };
        let request = stream.read().await.unwrap_or_default();
        if request.starts_with(b"stop") {
            return 0;
        }
        let _ = stream.write_all(core_id().0.to_string().as_bytes()).await;
        let _ = stream.close().await;
    }
}

fn run_case(name: &str) -> i32 {
    let port: u16 = std::env::var(PORT_VAR).ok().and_then(|p| p.parse().ok()).expect("RT_STEER_PORT");
    let address: SocketAddr = format!("127.0.0.1:{port}").parse().expect("address");
    let steer = if name == "hash" { Steer::Hash } else { Steer::Cpu };
    Runtime::builder()
        .cores(2)
        .memory_per_core(256 << 20)
        .build()
        .expect("build")
        .run(move |_: CoreId| serve(address, steer))
}

/// The core that answers a connection to `port`, if it connects.
fn core_of_a_connection(port: u16) -> Option<u32> {
    let mut stream = StdTcpStream::connect(("127.0.0.1", port)).ok()?;
    stream.write_all(b"which").ok()?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply).ok()?;
    reply.trim().parse().ok()
}

fn start(name: &str) -> (Child, u16) {
    let exe = std::env::current_exe().expect("this program");
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a free port").port();
    let child = Command::new(&exe).env(CASE_VAR, name).env(PORT_VAR, port.to_string()).spawn().expect("starts");
    let deadline = Instant::now() + Duration::from_secs(10);
    while StdTcpStream::connect(("127.0.0.1", port)).is_err() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    (child, port)
}

/// Sends `stop` until the process ends; whether it ended with code 0.
fn stop(mut child: Child, port: u16) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().expect("wait").is_none() && Instant::now() < deadline {
        if let Ok(mut s) = StdTcpStream::connect(("127.0.0.1", port)) {
            let _ = s.write_all(b"stop");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let status = child.try_wait().expect("wait");
    if status.is_none() {
        let _ = child.kill();
    }
    status.is_some_and(|s| s.success())
}

fn run_all() -> i32 {
    let cpus: Vec<u32> = get_current_cpuset().into_iter().take(2).collect();
    let mut failures = Vec::new();
    // Steering by CPU: a client pinned to the CPU of core k reaches core k.
    let (child, port) = start("cpu");
    let client = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for (core, cpu) in cpus.iter().enumerate() {
            pin_this_thread(*cpu);
            let landed: Vec<Option<u32>> = (0..20).map(|_| core_of_a_connection(port)).collect();
            seen.push((core, landed));
        }
        seen
    });
    for (core, landed) in client.join().expect("client") {
        if landed.iter().any(|c| *c != Some(u32::try_from(core).expect("a core"))) {
            failures.push(format!("cpu: a client on core {core}'s CPU reached {landed:?}"));
        }
    }
    if !stop(child, port) {
        failures.push("cpu: did not stop".to_owned());
    }
    // Steering by hash: 10,000 connections over two cores, each gets between 35 % and 65 %.
    let (child, port) = start("hash");
    let mut per_core = [0usize; 2];
    for _ in 0..HASHED {
        if let Some(core) = core_of_a_connection(port) {
            per_core[core as usize] += 1;
        }
    }
    let total: usize = per_core.iter().sum();
    if total != HASHED || per_core.iter().any(|&n| n * 100 < total * 35 || n * 100 > total * 65) {
        failures.push(format!("hash: {per_core:?} of {HASHED}"));
    }
    if !stop(child, port) {
        failures.push("hash: did not stop".to_owned());
    }
    println!("hash: {per_core:?}");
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
