//! `sendfile` (002 FR-015) with each backend: a sparse file of 2.5 GiB goes whole, past the 2 GiB a single
//! `sendfile(2)` call moves; a range that starts past 2 GiB arrives with its own bytes; a range longer than a short file
//! returns the bytes the file had; and bytes written before and after arrive in order. The peer is a thread of this
//! program reading over loopback. One engine per process: each backend runs in a child (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{SocketAddr, TcpStream as StdTcpStream};
use std::os::unix::fs::FileExt;
use std::process::Command;
use std::time::Duration;

use rt_runtime::{Backend, CoreId, ListenOptions, Runtime, listen, sendfile};

const CASE_VAR: &str = "RT_SENDFILE_BACKEND";
/// The size of the large file: past the 2 GiB one `sendfile(2)` call moves.
const LARGE: u64 = (5 << 30) / 2;
/// Where the marker past 2 GiB sits in the large file.
const FAR_OFFSET: u64 = (2 << 30) + 4096;
const FAR_MARKER: &[u8] = b"past two gibibytes";
const END_MARKER: &[u8] = b"the end of the large file";
const SHORT: &[u8] = b"short file";
/// How long the peer tries to connect before giving up.
const CONNECT_DEADLINE: Duration = Duration::from_secs(60);

/// A sparse file of `LARGE` bytes with the two markers.
fn large_file(dir: &std::path::Path) -> File {
    let path = dir.join("large");
    let mut file = File::options().read(true).write(true).create(true).truncate(true).open(&path).expect("large file");
    file.set_len(LARGE).expect("size");
    file.write_all_at(FAR_MARKER, FAR_OFFSET).expect("far marker");
    file.seek(SeekFrom::Start(LARGE - END_MARKER.len() as u64)).expect("seek");
    file.write_all(END_MARKER).expect("end marker");
    file
}

/// What the peer received: the byte count, the first bytes and the last bytes.
struct Received {
    count: u64,
    head: Vec<u8>,
    tail: Vec<u8>,
}

/// Reads everything from `address` and keeps the first and the last bytes.
fn read_all(address: SocketAddr) -> std::thread::JoinHandle<Received> {
    std::thread::spawn(move || {
        // The server may never listen (the runtime did not start, as when the kernel lacks the backend): the peer gives
        // up after a while so that the case fails instead of waiting for ever.
        let deadline = std::time::Instant::now() + CONNECT_DEADLINE;
        let mut stream = loop {
            if let Ok(stream) = StdTcpStream::connect(address) {
                break stream;
            }
            if std::time::Instant::now() > deadline {
                return Received { count: 0, head: Vec::new(), tail: Vec::new() };
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let mut buffer = vec![0u8; 1 << 20];
        let mut received = Received { count: 0, head: Vec::new(), tail: Vec::new() };
        loop {
            let n = stream.read(&mut buffer).unwrap_or(0);
            if n == 0 {
                return received;
            }
            if received.head.len() < 64 {
                received.head.extend_from_slice(&buffer[..n.min(64)]);
            }
            received.tail.extend_from_slice(&buffer[..n]);
            let keep = received.tail.len().saturating_sub(64);
            received.tail.drain(..keep);
            received.count += n as u64;
        }
    })
}

/// The sends of one connection; returns the first failure.
async fn send_all(address: SocketAddr, large: File, short: File) -> Result<(), String> {
    let listener = listen(address, ListenOptions::default()).map_err(|e| e.to_string())?;
    let (mut stream, _) = listener.accept().await.map_err(|e| e.to_string())?;
    stream.write_all(b"HEAD").await.map_err(|e| e.to_string())?;
    let far = sendfile(&mut stream, &large, FAR_OFFSET, FAR_MARKER.len() as u64).await.map_err(|e| e.to_string())?;
    if far != FAR_MARKER.len() as u64 {
        return Err(format!("the range past 2 GiB sent {far} bytes"));
    }
    let short_sent = sendfile(&mut stream, &short, 0, 1000).await.map_err(|e| e.to_string())?;
    if short_sent != SHORT.len() as u64 {
        return Err(format!("a short file sent {short_sent} bytes of {}", SHORT.len()));
    }
    let whole = sendfile(&mut stream, &large, 0, LARGE).await.map_err(|e| e.to_string())?;
    if whole != LARGE {
        return Err(format!("the large file sent {whole} bytes of {LARGE}"));
    }
    stream.write_all(b"TAIL").await.map_err(|e| e.to_string())?;
    stream.close().await.map_err(|e| e.to_string())
}

/// The bytes the peer must receive at the start and at the end, and in all.
fn expected() -> (Vec<u8>, Vec<u8>, u64) {
    let mut head = b"HEAD".to_vec();
    head.extend_from_slice(FAR_MARKER);
    head.extend_from_slice(SHORT);
    let mut tail = END_MARKER.to_vec();
    tail.extend_from_slice(b"TAIL");
    (head, tail, 4 + FAR_MARKER.len() as u64 + SHORT.len() as u64 + LARGE + 4)
}

fn run_case(backend: &str) -> i32 {
    let backend = match backend {
        "io_uring" => Backend::IoUring,
        "epoll" => Backend::Epoll,
        _ => Backend::LinuxAio,
    };
    let dir = std::env::temp_dir().join(format!("rt-sendfile-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temporary directory");
    let large = large_file(&dir);
    std::fs::write(dir.join("short"), SHORT).expect("short file");
    let short = File::open(dir.join("short")).expect("short file");
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a port").port();
    let address: SocketAddr = format!("127.0.0.1:{port}").parse().expect("address");
    let peer = read_all(address);
    let runtime =
        Runtime::builder().cores(1).memory_per_core(256 << 20).reactor_backend(backend).build().expect("build");
    let code = runtime.run(move |_: CoreId| {
        let (large, short) = (large.try_clone().expect("large"), short.try_clone().expect("short"));
        async move {
            match send_all(address, large, short).await {
                Ok(()) => 0,
                Err(reason) => {
                    println!("failure: {reason}");
                    1
                }
            }
        }
    });
    let received = peer.join().expect("the peer ends");
    let _ = std::fs::remove_dir_all(&dir);
    if code != 0 {
        println!("failure: the runtime with {backend:?} ended with exit code {code}");
        return code;
    }
    let (head, tail, count) = expected();
    if received.count != count || !received.head.starts_with(&head) || !received.tail.ends_with(&tail) {
        println!(
            "failure: received {} bytes of {count}, head {:?}",
            received.count,
            String::from_utf8_lossy(&received.head)
        );
        return 1;
    }
    0
}

fn run_all() -> i32 {
    let exe = std::env::current_exe().expect("this program");
    let mut failures = Vec::new();
    for backend in ["io_uring", "epoll", "linux-aio"] {
        let output = Command::new(&exe).env(CASE_VAR, backend).output().expect("the case runs");
        if !output.status.success() {
            failures.push(format!("{backend}: {}, {}", output.status, String::from_utf8_lossy(&output.stdout)));
        }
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
        Ok(backend) => run_case(&backend),
        Err(_) => run_all(),
    };
    std::process::exit(code);
}
