//! The startup of the runtime (002 SC-002): every core opens its listener on the port of `RT_STARTUP_PORT`, and the
//! last core to have it prints `ready <microseconds>`, the time since `RT_STARTUP_EPOCH_NS` (nanoseconds since the
//! Unix epoch, taken by the launcher just before it starts this program); then every core returns and the program
//! ends. `bench/scenarios/startup-size` runs it as a static musl executable.

#[cfg(target_os = "linux")]
rt_runtime::use_engine_allocator!();

#[cfg(target_os = "linux")]
mod startup {
    use std::net::SocketAddr;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use rt_runtime::{CoreId, ListenOptions, Runtime, core_count, listen};

    static LISTENING: AtomicU32 = AtomicU32::new(0);

    /// The time since `epoch_ns`.
    fn since(epoch_ns: u128) -> Duration {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        Duration::from_nanos(u64::try_from(now.saturating_sub(epoch_ns)).unwrap_or(u64::MAX))
    }

    /// Opens this core's listener and reports when it is the last one.
    fn open(address: SocketAddr, epoch_ns: u128) -> i32 {
        let Ok(listener) = listen(address, ListenOptions::default()) else {
            return 1;
        };
        if LISTENING.fetch_add(1, Ordering::SeqCst) + 1 == core_count() {
            println!("ready {}", since(epoch_ns).as_micros());
        }
        drop(listener);
        0
    }

    pub(crate) fn main() -> i32 {
        let port = std::env::var("RT_STARTUP_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
        let epoch_ns: u128 = std::env::var("RT_STARTUP_EPOCH_NS").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
        let address = SocketAddr::from(([127, 0, 0, 1], port));
        match Runtime::builder().build() {
            Ok(runtime) => runtime.run(move |_: CoreId| {
                let code = open(address, epoch_ns);
                async move { code }
            }),
            Err(e) => {
                eprintln!("startup: {e}");
                1
            }
        }
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    std::process::exit(startup::main());
}
