//! The profile of the cores that the server gives (053 FR-013).

use std::io::{self, ErrorKind};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rt_abi::symbolize::locate;
use rt_runtime::profile::{HERTZ, take};
use rt_std_http::fetch_bridge::Later;
use rt_std_http::health::NoProfile;
use rt_std_telemetry::profile::{Line, Stack, Taken, pprof};

/// What says who may take samples.
const PARANOID: &str = "/proc/sys/kernel/perf_event_paranoid";

/// Samples the cores during `time`.
pub fn profile(time: Duration) -> Later<Result<Vec<u8>, NoProfile>> {
    Box::pin(async move {
        let start = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let stacks = take(time).await.map_err(|error| refused(&error))?;
        let stacks: Vec<Stack<'_>> = stacks
            .iter()
            .map(|stack| Stack { core: stack.core, addresses: &stack.addresses, count: stack.count })
            .collect();
        let nanos = |time: Duration| u64::try_from(time.as_nanos()).unwrap_or(u64::MAX);
        Ok(pprof(&stacks, Taken { start: nanos(start), nanos: nanos(time), hertz: HERTZ }, lines))
    })
}

fn lines(address: usize) -> Vec<Line<'static>> {
    let places = locate(address).into_iter().flatten();
    places.map(|place| Line { function: place.function, file: place.file, line: place.line }).collect()
}

fn refused(error: &io::Error) -> NoProfile {
    if error.kind() == ErrorKind::ResourceBusy {
        return NoProfile::Another;
    }
    let level = std::fs::read_to_string(PARANOID).unwrap_or_default();
    NoProfile::Refused(format!(
        "the kernel does not let the process sample itself: {error}; kernel.perf_event_paranoid is {} and has to be 2 or \
         less, and a container needs perf_event_open in its seccomp profile",
        level.trim()
    ))
}
