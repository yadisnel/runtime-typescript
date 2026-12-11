//! The plaintext server of the `TechEmpower` tests, built directly on `rt-runtime` (002 SC-003): every core listens on
//! the port of `RT_PLAINTEXT_PORT` (8080 by default) and answers each request of a keep-alive connection, pipelined
//! ones included, with `Hello, World!`. `bench/scenarios/engine-plaintext` loads it with `wrk`. With
//! `RT_PLAINTEXT_BLOCKING_CALLS=n` each core also keeps `n` blocking calls of 10 ms of CPU work in flight, on a pool of
//! `RT_CORES × n` threads, the load of `bench/scenarios/blocking-interference` (SC-005).

#[cfg(target_os = "linux")]
rt_runtime::use_engine_allocator!();

#[cfg(target_os = "linux")]
mod server {
    use std::net::SocketAddr;

    use std::time::{Duration, Instant};

    use rt_runtime::{CoreId, ListenOptions, Runtime, TcpStream, listen, spawn, spawn_blocking};

    /// The answer to one request, with a fixed date: the benchmark measures the server, not the clock.
    const RESPONSE: &[u8] = b"HTTP/1.1 200 OK\r\nServer: rt\r\nContent-Type: text/plain\r\nContent-Length: 13\r\n\
Date: Thu, 01 Jan 2026 00:00:00 GMT\r\n\r\nHello, World!";
    /// The end of a request's head; the plaintext requests have no body.
    const END_OF_HEAD: &[u8] = b"\r\n\r\n";
    const DEFAULT_PORT: u16 = 8080;
    /// The CPU work of one blocking call (SC-005).
    const BLOCKING_CALL: Duration = Duration::from_millis(10);

    /// Spins on the CPU for `BLOCKING_CALL`.
    fn busy_call() {
        let start = Instant::now();
        while start.elapsed() < BLOCKING_CALL {
            std::hint::spin_loop();
        }
    }

    /// Keeps one blocking call in flight for as long as the core runs.
    async fn keep_blocking_busy() {
        while spawn_blocking(busy_call).await.is_ok() {}
    }

    /// Answers every complete request in `pending` and keeps the incomplete rest.
    fn answer(pending: &mut Vec<u8>, out: &mut Vec<u8>) {
        let mut consumed = 0;
        while let Some(at) = pending[consumed..].windows(END_OF_HEAD.len()).position(|w| w == END_OF_HEAD) {
            consumed += at + END_OF_HEAD.len();
            out.extend_from_slice(RESPONSE);
        }
        pending.drain(..consumed);
    }

    async fn connection(mut stream: TcpStream) {
        let mut pending = Vec::new();
        let mut out = Vec::new();
        while let Ok(bytes) = stream.read().await {
            if bytes.is_empty() {
                break;
            }
            pending.extend_from_slice(&bytes);
            answer(&mut pending, &mut out);
            if !out.is_empty() && stream.write_all(&out).await.is_err() {
                break;
            }
            out.clear();
        }
        let _ = stream.close().await;
    }

    async fn serve(address: SocketAddr, blocking_calls: u32) -> i32 {
        for _ in 0..blocking_calls {
            spawn(keep_blocking_busy());
        }
        let Ok(listener) = listen(address, ListenOptions::default()) else {
            return 1;
        };
        while let Ok((stream, _)) = listener.accept().await {
            spawn(connection(stream));
        }
        0
    }

    pub(crate) fn main() -> i32 {
        let port = std::env::var("RT_PLAINTEXT_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT);
        let address = SocketAddr::from(([0, 0, 0, 0], port));
        let blocking_calls: u32 =
            std::env::var("RT_PLAINTEXT_BLOCKING_CALLS").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
        let mut builder = Runtime::builder();
        if blocking_calls > 0 {
            let cores = std::env::var("RT_CORES").ok().and_then(|n| n.parse::<u32>().ok()).unwrap_or(1);
            builder = builder.blocking(cores * blocking_calls, 1024);
        }
        match builder.build() {
            Ok(runtime) => runtime.run(move |_: CoreId| serve(address, blocking_calls)),
            Err(e) => {
                eprintln!("plaintext: {e}");
                1
            }
        }
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    std::process::exit(server::main());
}
