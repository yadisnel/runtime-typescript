//! Samples of the stack of a thread while it uses its CPU, which the kernel takes (`perf_event_open(2)`).

use std::sync::atomic::{AtomicU64, Ordering};

use crate::engine::core::future::{ExceptionPtr, SystemError};
use crate::engine::core::internal::linux_abi::nr;
use crate::engine::core::internal::stall_detector::PerfEventMmapPage;
use crate::engine::core::posix::{FileDesc, MmapArea};
use crate::engine::core::reactor_backend::errno;

/// `struct perf_event_attr`, up to `PERF_ATTR_SIZE_VER0`.
#[repr(C)]
#[derive(Default)]
struct Attributes {
    kind: u32,
    size: u32,
    config: u64,
    sample_frequency: u64,
    sample_type: u64,
    read_format: u64,
    flags: u64,
    wakeup_events: u32,
    breakpoint_kind: u32,
    config1: u64,
}

const SOFTWARE: u32 = 1;
const TASK_CLOCK: u64 = 1;
const CALL_CHAIN: u64 = 1 << 5;
const EXCLUDE_KERNEL: u64 = 1 << 5;
const EXCLUDE_HYPERVISOR: u64 = 1 << 6;
/// The number of `sample_frequency` is one of samples per second.
const FREQUENCY: u64 = 1 << 10;
const EXCLUDE_KERNEL_CALLS: u64 = 1 << 21;
const CLOSE_ON_EXEC: u64 = 1 << 3;
/// `PERF_RECORD_SAMPLE`.
const SAMPLE: u32 = 9;
const WORD: usize = size_of::<u64>();
/// The first of the values that say of what the next addresses are, and are none themselves (`PERF_CONTEXT_MAX`).
const CONTEXTS: u64 = 4095_u64.wrapping_neg();
/// The bytes of the samples that wait: two seconds of the deepest stacks at 99 per second.
const RING: usize = 256 << 10;

unsafe extern "C" {
    fn syscall(number: i64, ...) -> i64;
    fn getpagesize() -> i32;
}

/// The number of the current thread in the kernel.
#[must_use]
pub fn thread() -> i32 {
    // SAFETY: `gettid` takes nothing and always gives a number.
    let number = unsafe { syscall(nr::GETTID) };
    i32::try_from(number).unwrap_or_default()
}

/// The samples of a thread, from its start until it is dropped.
pub struct CpuSamples {
    ring: MmapArea,
    page: usize,
    size: usize,
    _descriptor: FileDesc,
}

impl CpuSamples {
    /// Begins to take `hertz` samples of each second that `thread`, one of this process, uses its CPU outside the kernel.
    ///
    /// # Errors
    ///
    /// The system error: `EACCES` or `EPERM` when `perf_event_paranoid` or the container do not allow it.
    pub fn of(thread: i32, hertz: u64) -> Result<Self, ExceptionPtr> {
        let attributes = Attributes {
            kind: SOFTWARE,
            size: u32::try_from(size_of::<Attributes>()).unwrap_or_default(),
            config: TASK_CLOCK,
            sample_frequency: hertz,
            sample_type: CALL_CHAIN,
            flags: EXCLUDE_KERNEL | EXCLUDE_HYPERVISOR | FREQUENCY | EXCLUDE_KERNEL_CALLS,
            ..Attributes::default()
        };
        let (any_core, no_group) = (-1_i32, -1_i32);
        // SAFETY: `attributes` lives during the call, and has the size that it says.
        let descriptor = unsafe {
            syscall(
                nr::PERF_EVENT_OPEN,
                &raw const attributes,
                thread,
                any_core,
                no_group,
                CLOSE_ON_EXEC,
            )
        };
        let descriptor = i32::try_from(descriptor).unwrap_or(-1);
        if descriptor < 0 {
            return Err(ExceptionPtr::from(SystemError::new(errno(), "perf_event_open() failed")));
        }
        let descriptor = FileDesc::from_fd(descriptor);
        // SAFETY: it takes nothing.
        let page = usize::try_from(unsafe { getpagesize() }).unwrap_or(4096);
        let size = RING.max(page);
        let ring = descriptor.map_shared_rw(page + size, 0)?;
        Ok(Self { ring, page, size, _descriptor: descriptor })
    }

    /// Gives to `each` the addresses of every sample since the last call: that of the instruction that ran, and those after
    /// the calls that it was in, the innermost one first.
    pub fn read(&mut self, each: &mut dyn FnMut(&[u64])) {
        let control: *mut PerfEventMmapPage = self.ring.get().cast();
        // SAFETY: the kernel keeps the control page at the start of the mapping, and writes `data_head` as this reads it.
        let (head, tail) = unsafe {
            (
                AtomicU64::from_ptr(&raw mut (*control).data_head),
                AtomicU64::from_ptr(&raw mut (*control).data_tail),
            )
        };
        let (end, mut at) = (head.load(Ordering::Acquire), tail.load(Ordering::Relaxed));
        let mut addresses = Vec::new();
        while at < end {
            // A header is of one word: the kind in 32 bits, 16 bits of flags and the bytes of the record in 16.
            let header = self.word(at).to_ne_bytes();
            let kind = u32::from_ne_bytes([header[0], header[1], header[2], header[3]]);
            let length = u64::from(u16::from_ne_bytes([header[6], header[7]]));
            if length == 0 {
                break;
            }
            if kind == SAMPLE {
                let first = at + 2 * WORD as u64;
                let count = self.word(at + WORD as u64);
                addresses.clear();
                addresses.extend(
                    (0..count)
                        .map(|place| self.word(first + place * WORD as u64))
                        .filter(|a| *a < CONTEXTS),
                );
                each(&addresses);
            }
            at += length;
        }
        tail.store(end, Ordering::Release);
    }

    /// The word at `place` of all that the kernel wrote, whose records have whole words.
    fn word(&self, place: u64) -> u64 {
        let at = usize::try_from(place).unwrap_or_default() & (self.size - 1);
        // SAFETY: the place is inside the ring, which follows the control page, and the kernel does not write what is before
        // `data_head` until `data_tail` goes over it.
        unsafe { self.ring.get().add(self.page + at).cast::<u64>().read_volatile() }
    }
}
