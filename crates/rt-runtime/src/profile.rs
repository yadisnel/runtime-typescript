//! What the cores do with their CPU: the stacks that the kernel samples (053 FR-013).

use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use rt_engine::engine::core::cpu_samples::{CpuSamples, thread};
use rt_engine::engine::core::sleep::sleep_steady;

use crate::listen::io_error;

/// The samples of each second of a core. No timer of a program goes at the same step.
pub const HERTZ: u64 = 99;
/// The time between two reads of the samples, which wait in a ring of the kernel.
const BETWEEN_READS: Duration = Duration::from_secs(1);

/// The number of each core and the one of its thread in the kernel.
static THREADS: Mutex<Vec<(u32, i32)>> = Mutex::new(Vec::new());
static IS_TAKEN: AtomicBool = AtomicBool::new(false);

/// A stack that a core was in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stack {
    /// The core.
    pub core: u32,
    /// The address of the instruction, and those of the calls that it was in, the innermost one first.
    pub addresses: Vec<usize>,
    /// How many samples found it.
    pub count: u64,
}

/// The current core begins.
pub(crate) fn enter(core: crate::CoreId) {
    THREADS.lock().unwrap_or_else(PoisonError::into_inner).push((core.0, thread()));
}

/// The turn of who takes the only profile that there is at a time.
struct Turn;

impl Turn {
    fn take() -> Option<Self> {
        (!IS_TAKEN.swap(true, Ordering::Acquire)).then_some(Self)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        IS_TAKEN.store(false, Ordering::Release);
    }
}

/// Samples every core during `time`. Nothing is sampled when the future is dropped, nor before or after it.
///
/// # Errors
///
/// [`io::ErrorKind::ResourceBusy`] while there is another profile, and the system error when the kernel gives no samples.
pub async fn take(time: Duration) -> io::Result<Vec<Stack>> {
    let _turn = Turn::take().ok_or(io::ErrorKind::ResourceBusy)?;
    let threads = THREADS.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let mut cores = Vec::new();
    for (core, thread) in threads {
        cores.push((core, CpuSamples::of(thread, HERTZ).map_err(|error| io_error(&error))?));
    }
    let mut found = HashMap::new();
    let start = Instant::now();
    loop {
        let left = time.saturating_sub(start.elapsed());
        // It only fails when the program ends.
        let _ = sleep_steady(left.min(BETWEEN_READS)).await;
        for (core, samples) in &mut cores {
            samples.read(&mut |addresses| {
                *found.entry((*core, calls(addresses))).or_insert(0) += 1;
            });
        }
        if left <= BETWEEN_READS {
            break;
        }
    }
    let mut stacks: Vec<Stack> =
        found.into_iter().map(|((core, addresses), count)| Stack { core, addresses, count }).collect();
    stacks.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| (a.core, &a.addresses).cmp(&(b.core, &b.addresses))));
    Ok(stacks)
}

/// The addresses of a sample, with that of each call in place of the one after it, where the call returns.
fn calls(addresses: &[u64]) -> Vec<usize> {
    let of_call = |(place, address): (usize, &u64)| {
        usize::try_from(*address).unwrap_or_default().saturating_sub(usize::from(place > 0))
    };
    addresses.iter().enumerate().map(of_call).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_of_a_call_is_before_the_one_where_it_returns() {
        assert_eq!(calls(&[40, 100, 0]), [40, 99, 0]);
        assert!(calls(&[]).is_empty());
    }

    #[test]
    fn there_is_one_profile_at_a_time() {
        let turn = Turn::take();
        assert!(turn.is_some() && Turn::take().is_none());
        drop(turn);
        assert!(Turn::take().is_some());
    }
}
