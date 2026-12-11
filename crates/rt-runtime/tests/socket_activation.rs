//! Socket activation on Linux (002 FR-014): a launcher opens a listening socket on descriptor 3 and executes this
//! program with `LISTEN_PID` set to its own process id (which the program keeps), `LISTEN_FDS=1` and
//! `LISTEN_FDNAMES=http`, as systemd does; the program serves on that socket through `listen` with the name `http`,
//! without binding a socket of its own. The launcher is a short Python
//! program, so that this test needs no `unsafe` to place the descriptor. The program is the test (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream as StdTcpStream};
use std::process::Command;
use std::time::{Duration, Instant};

use rt_runtime::{CoreId, ListenOptions, Runtime, listen};

const CASE_VAR: &str = "RT_ACTIVATION_CASE";
const PORT_VAR: &str = "RT_ACTIVATION_PORT";

/// Opens a listening socket on 127.0.0.1 at the port of `RT_ACTIVATION_PORT`, places it on descriptor 3, and executes
/// the program named by the arguments with the variables of socket activation.
const LAUNCHER: &str = r#"
import os, socket, sys
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(("127.0.0.1", int(os.environ["RT_ACTIVATION_PORT"])))
s.listen(16)
os.dup2(s.fileno(), 3)
os.set_inheritable(3, True)
env = dict(os.environ, LISTEN_PID=str(os.getpid()), LISTEN_FDS="1", LISTEN_FDNAMES="http")
os.execve(sys.argv[1], sys.argv[1:], env)
"#;

fn run_case() -> i32 {
    let port: u16 = std::env::var(PORT_VAR).ok().and_then(|p| p.parse().ok()).expect(PORT_VAR);
    let address: SocketAddr = format!("127.0.0.1:{port}").parse().expect("address");
    let runtime = Runtime::builder().cores(1).memory_per_core(256 << 20).build().expect("build");
    runtime.run(move |_: CoreId| async move {
        let options = ListenOptions { name: Some("http".into()), ..ListenOptions::default() };
        let Ok(listener) = listen(address, options) else {
            return 2;
        };
        let Ok((mut stream, _)) = listener.accept().await else {
            return 3;
        };
        let _ = stream.read().await;
        let _ = stream.write_all(b"activated").await;
        let _ = stream.close().await;
        0
    })
}

fn run_all() -> i32 {
    let exe = std::env::current_exe().expect("this program");
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a port").port();
    let mut child = Command::new("python3")
        .args(["-I", "-c", LAUNCHER])
        .arg(&exe)
        .env(CASE_VAR, "activated")
        .env(PORT_VAR, port.to_string())
        .spawn()
        .expect("the launcher starts");
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut reply = String::new();
    while Instant::now() < deadline {
        if let Ok(mut stream) = StdTcpStream::connect(("127.0.0.1", port)) {
            let _ = stream.write_all(b"hello");
            let _ = stream.read_to_string(&mut reply);
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let status = child.wait().expect("the program ends");
    if reply == "activated" && status.success() {
        0
    } else {
        eprintln!("failed: reply {reply:?}, {status}");
        1
    }
}

pub(crate) fn main() {
    let code = if std::env::var(CASE_VAR).is_ok() { run_case() } else { run_all() };
    std::process::exit(code);
}
