//! The server of the handover tests, shared by `handover.rs` and `handover_load.rs`: the `old`
//! and `new` cases each program runs in a child, and the helpers that start, call and stop them.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream as StdTcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use rt_runtime::{CoreId, ListenOptions, Runtime, handover_listen, handover_take, listen};

pub(crate) const CASE_VAR: &str = "RT_HANDOVER_CASE";
pub(crate) const PORT_VAR: &str = "RT_HANDOVER_PORT";
pub(crate) const PATH_VAR: &str = "RT_HANDOVER_PATH";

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

pub(crate) fn run_case(name: &str) -> i32 {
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
            // The process before accepts nothing from here on, so these wait until this one listens.
            let asking: Vec<_> = (0..8).map(|_| std::thread::spawn(move || who_answers(port))).collect();
            let code = runtime.run(move |_: CoreId| serve(address, "new"));
            let answers: Vec<_> = asking.into_iter().map(|one| one.join().expect("an answer")).collect();
            assert!(answers.iter().all(|who| who.as_deref() == Ok("new")), "{answers:?}");
            code
        }
        _ => 100,
    }
}

/// The first word of the answer to a connection to `port`, or what went wrong.
pub(crate) fn who_answers(port: u16) -> Result<String, String> {
    let mut stream = StdTcpStream::connect(("127.0.0.1", port)).map_err(|e| format!("connect: {e}"))?;
    stream.write_all(b"who").map_err(|e| format!("write: {e}"))?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply).map_err(|e| format!("read: {e}"))?;
    reply.split(' ').next().filter(|w| !w.is_empty()).map(str::to_owned).ok_or_else(|| "an empty reply".to_owned())
}

pub(crate) fn spawn(case: &str, port: u16, path: &Path) -> Child {
    Command::new(std::env::current_exe().expect("this program"))
        .env(CASE_VAR, case)
        .env(PORT_VAR, port.to_string())
        .env(PATH_VAR, path)
        .spawn()
        .expect("starts")
}

/// Waits for `child` to end, up to `limit`; whether it ended with code 0.
pub(crate) fn ended_well(child: &mut Child, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait().expect("wait") {
            if !status.success() {
                eprintln!("a server ended with {status}");
            }
            return status.success();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    eprintln!("a server has not ended in {limit:?}");
    let _ = child.kill();
    false
}

pub(crate) fn temp_path(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rt-handover-{tag}-{}.sock", std::process::id()))
}

/// Waits until `port` answers `who`, up to `deadline`.
pub(crate) fn wait_for(port: u16, who: &str, deadline: Instant) {
    while who_answers(port).as_deref() != Ok(who) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Tells every core of `child` to stop, and whether it then ended with code 0.
pub(crate) fn stop(child: &mut Child, port: u16) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().expect("wait").is_none() && Instant::now() < deadline {
        if let Ok(mut s) = StdTcpStream::connect(("127.0.0.1", port)) {
            let _ = s.write_all(b"stop");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    ended_well(child, Duration::from_secs(1))
}
