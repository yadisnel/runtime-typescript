//! Assignment of CPUs, memory and I/O queues to the shards at start-up.
//!
//! [`allocate`] takes a [`Configuration`] (requested CPUs and memory, I/O queue settings) and
//! returns [`Resources`]: for every shard, its CPU and the memory it gets on each NUMA node, plus
//! the [`IoQueueTopology`] that maps shards to I/O groups. Limits of the Linux control group
//! ([`cgroup`]) and the kernel's own reservation are respected; [`parse_cpuset`] parses CPU lists
//! in `cpuset(7)` format.
//!
//! With the `hwloc` feature the real topology (NUMA nodes, cores, caches) is read through hwloc
//! 2.x, shards are spread over it, and memory is split per NUMA node. Without it, all CPUs are
//! treated as one node and every shard is its own I/O group member of a single group.

use std::collections::{BTreeSet, HashMap};
use std::hash::{BuildHasherDefault, Hasher};

/// A hasher that returns the integer (or pointer) key itself.
///
/// The iteration order of the maps in this module decides how orphan shards are spread over I/O
/// coordinators and orphan CPUs over NUMA nodes. With the identity hash that order is the same on
/// every run (a randomly seeded hash would change it at each start), and no hashing is paid.
#[derive(Debug, Default, Clone, Copy)]
pub struct IdentityHasher(u64);

impl Hasher for IdentityHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 << 8) | u64::from(b);
        }
    }

    #[inline]
    fn write_u32(&mut self, n: u32) {
        self.0 = u64::from(n);
    }

    #[inline]
    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }

    #[inline]
    fn write_usize(&mut self, n: usize) {
        self.0 = n as u64;
    }
}

/// Hash map keyed by an integer or a pointer, with the identity hash (deterministic order).
pub type UnorderedMap<K, V> = HashMap<K, V, BuildHasherDefault<IdentityHasher>>;
use std::str::FromStr;

use crate::engine::core::future::{ExceptionPtr, RuntimeError, make_exception_ptr};
use crate::engine::core::reactor::engine_logger;
use crate::engine::core::sstring::Sstring;
use crate::{log_debug, log_warn};

/// The `cpu_set_t` CPU mask of `sched_setaffinity(2)`, defined in `posix`.
pub use crate::engine::core::posix::CpuSetT;

/// Number of CPUs a [`CpuSetT`] can hold (`CPU_SETSIZE`).
pub const CPU_SETSIZE: usize = CpuSetT::SETSIZE;

use crate::engine::core::io_queue::{IoGroup, IoQueue};

/// A set of CPU numbers, kept sorted.
pub type Cpuset = BTreeSet<u32>;

/// Ownership of the hwloc topology.
pub mod hwloc {
    /// The topology holder.
    pub mod internal {





        /// Without the `hwloc` feature there is no topology to hold.
               #[derive(Debug, Default)]
        pub struct TopologyHolder {}
    }
}

/// What [`allocate`] is asked for.
#[derive(Default)]
pub struct Configuration {
    /// Memory to give the shards in total; `None` for everything usable.
    pub total_memory: Option<usize>,
    /// Memory left to the OS when `total_memory` is not given; `None` for the default
    /// (at least 1.5 GiB or 7% of the machine).
    pub reserve_memory: Option<usize>,
    /// Extra memory left to the OS per shard.
    pub reserve_additional_memory_per_shard: usize,
    /// Number of shards.
    pub cpus: usize,
    /// The CPUs the shards run on.
    pub cpu_set: Cpuset,
    /// Whether CPUs with no local NUMA node may be assigned to remote nodes.
    pub assign_orphan_cpus: bool,
    /// The CPUs that coordinate I/O queues, if given explicitly.
    pub io_queues: Vec<u32>,
    /// Number of I/O groups; 0 for one per NUMA node.
    pub num_io_groups: u32,
    /// The machine topology, loaded when needed.
    pub topology: hwloc::internal::TopologyHolder,
}

/// A share of memory on one NUMA node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    /// Size in bytes.
    pub bytes: usize,
    /// NUMA node id.
    pub nodeid: u32,
}

/// Mapping of shards to I/O groups, and the I/O queues and groups themselves once created.
///
/// The reactor threads share it while they start: the vectors are
/// sized before, `shard_to_group` and `shards_in_group` are only read, each shard writes
/// only its own slot of `queues`, and `groups` is touched only with `lock` held. The slots and
/// the groups are therefore cells, so that no thread needs a `&mut` to the shared topology.
pub struct IoQueueTopology {
    /// Each shard's I/O queue, written once by that shard.
    pub queues:
        Vec<std::cell::UnsafeCell<Option<crate::engine::core::shared_ptr::SharedPtr<IoQueue>>>>,
    /// The I/O group of each shard.
    pub shard_to_group: Vec<u32>,
    /// Number of shards in each group.
    pub shards_in_group: Vec<u32>,
    /// The I/O groups, created by the first shard of each that starts. Guarded by `lock`.
    pub groups: std::cell::UnsafeCell<Vec<Option<std::sync::Arc<IoGroup>>>>,
    /// Guards `groups`.
    pub lock: crate::engine::util::spinlock::util::Spinlock,
}

// SAFETY: see the type: the shared parts are read-only, each slot of `queues` is written by
// its shard only, and `groups` only under `lock`; the queues and groups themselves are moved
// to the shard that uses them.
unsafe impl Sync for IoQueueTopology {}

/// One shard's CPU and memory.
#[derive(Debug, Clone, Default)]
pub struct Cpu {
    /// The CPU the shard runs on.
    pub cpu_id: u32,
    /// The shard's memory, per NUMA node.
    pub mem: Vec<Memory>,
}

/// The result of [`allocate`].
#[derive(Default)]
pub struct Resources {
    /// One entry per shard, in shard order.
    pub cpus: Vec<Cpu>,
    /// The I/O queue topology of each device id (0 for the default).
    pub ioq_topology: UnorderedMap<u32, IoQueueTopology>,
    /// The CPUs of each NUMA node id.
    pub numa_node_id_to_cpuset: UnorderedMap<u32, Cpuset>,
}

/// Parses the whole of `s` as a `T`; fails with a runtime error naming the input otherwise.
fn lexical_cast<T: FromStr>(s: &str) -> Result<T, ExceptionPtr> {
    s.parse::<T>()
        .map_err(|_| make_exception_ptr(RuntimeError::new(format!("cannot parse value: {}", s))))
}

/// Matches `(\d+-)?(\d+)(,(\d+-)?(\d+))*` against the whole string.
fn matches_cpuset_regex(value: &str) -> bool {
    fn digits(b: &[u8], mut i: usize) -> Option<usize> {
        let s = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i > s { Some(i) } else { None }
    }
    // One item: an optional "N-" then "N".
    fn item(b: &[u8], i: usize) -> Option<usize> {
        let j = digits(b, i)?;
        if j < b.len()
            && b[j] == b'-'
            && let Some(k) = digits(b, j + 1)
        {
            return Some(k);
        }
        Some(j)
    }
    let b = value.as_bytes();
    let mut i = match item(b, 0) {
        Some(i) => i,
        None => return false,
    };
    while i < b.len() {
        if b[i] != b',' {
            return false;
        }
        i = match item(b, i + 1) {
            Some(j) => j,
            None => return false,
        };
    }
    true
}

/// Parses a CPU list in `cpuset(7)` list format, such as `"0,1-3,7"`.
///
/// Returns `None` if the text does not have that form or a range is reversed (`"3-1"`), so that
/// option validation can report it.
///
/// # Errors
/// Fails if a number does not fit in a `u32`.
pub fn parse_cpuset(value: String) -> Result<Option<Cpuset>, ExceptionPtr> {
    if matches_cpuset_regex(&value) {
        let ranges: Vec<&str> = value.split(',').collect();
        let mut ret = Cpuset::new();
        for range in ranges {
            let mut beg = range;
            let mut end = range;
            if let Some(dash) = range.find('-') {
                beg = &range[..dash];
                end = &range[dash + 1..];
            }
            let b: u32 = lexical_cast(beg)?;
            let e: u32 = lexical_cast(end)?;

            if b > e {
                return Ok(None);
            }

            for i in b..=e {
                ret.insert(i);
            }
        }
        return Ok(Some(ret));
    }
    Ok(None)
}

/// Reading of Linux control group settings, v1 or v2 (re-exported by
/// [`core::cgroup`](crate::engine::core::cgroup)).
pub mod cgroup {
    use super::*;
    use crate::engine::util::read_first_line::read_first_line;
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    /// Returns the CPUs the process's cpuset controller allows, or `None` (with a warning) if they
    /// cannot be read or parsed.
    pub fn cpu_set() -> Option<Cpuset> {
        let cpuset = read_setting_v1v2_as::<String>(
            "cpuset/cpuset.cpus".to_string(),
            "cpuset.cpus.effective".to_string(),
        );
        if let Some(cpuset) = cpuset {
            return super::parse_cpuset(cpuset).ok().flatten();
        }

        log_warn!(engine_logger(), "Unable to parse cgroup's cpuset. Ignoring.");
        None
    }

    /// Returns the memory limit of the process's cgroup in bytes, or `usize::MAX` if there is
    /// none or it cannot be read.
    pub fn memory_limit() -> usize {
        read_setting_v1v2_as::<usize>(
            "memory/memory.limit_in_bytes".to_string(),
            "memory.max".to_string(),
        )
        .unwrap_or(usize::MAX)
    }

    /// Parses the first line of the file at `path` as a `T`; `None` (with a warning) if it cannot
    /// be read or parsed.
    pub fn read_setting_as<T: FromStr>(path: String) -> Option<T> {
        let r = (|| -> Result<T, ExceptionPtr> {
            let line = read_first_line(Path::new(&path))?;
            lexical_cast::<T>(line.as_str())
        })();
        match r {
            Ok(v) => return Some(v),
            Err(_) => {
                log_warn!(engine_logger(), "Couldn't read cgroup file {}.", path);
            }
        }

        None
    }

    /// Returns the cgroup directory of the process on a cgroups-v2-only system, or `None` on a v1
    /// or hybrid one.
    ///
    /// On v2, `/proc/self/cgroup` reads `"0::<cgroup-dir-path>"`; hybrid configurations are not
    /// supported.
    ///
    /// # Errors
    /// Fails if `/proc/self/cgroup` cannot be read or is empty.
    fn cgroup2_path_my_pid() -> Result<Option<PathBuf>, ExceptionPtr> {
        let cline: Sstring = match read_first_line(Path::new("/proc/self/cgroup")) {
            Ok(l) => l,
            Err(_) => {
                // '/proc/self/cgroup' must be there. If not - there is an issue
                // with the system configuration.
                return Err(make_exception_ptr(RuntimeError::new(
                    "no cgroup data for our process".to_string(),
                )));
            }
        };

        // for a V2-only system, we expect exactly one line:
        // 0::<abs-path-to-cgroup>
        let s = cline.as_str();
        match s.as_bytes().first() {
            Some(b'0') => {}
            Some(_) => {
                // This is either a v1 system, or system configured with a hybrid of v1 & v2.
                // We do not support such combinations of v1 and v2 at this point.
                log_debug!(engine_logger(), "Not a cgroups-v2-only system");
                return Ok(None);
            }
            None => {
                return Err(make_exception_ptr(RuntimeError::new(
                    "out of range: the cgroup line is empty".to_string(),
                )));
            }
        }

        // the path is guaranteed to start with '0::/'
        Ok(Some(PathBuf::from(format!("/sys/fs/cgroup/{}", s.get(4..).unwrap_or("")))))
    }

    /// Walks the cgroups v2 hierarchy bottom-up, from the process's cgroup up to `/sys/fs/cgroup`,
    /// and returns the first path where `filename` exists.
    fn locate_lowest_cgroup2(mut lowest_subdir: PathBuf, filename: String) -> Option<PathBuf> {
        // locate the lowest subgroup containing the named file (i.e.
        // handles the requested control by itself)
        loop {
            //  does the cgroup settings file exist?
            let set_path = lowest_subdir.join(&filename);
            if set_path.exists() {
                return Some(set_path);
            }

            lowest_subdir = match lowest_subdir.parent() {
                Some(p) => p.to_path_buf(),
                None => PathBuf::new(),
            };
            if lowest_subdir == Path::new("/sys/fs") || lowest_subdir.as_os_str().is_empty() {
                break;
            }
        }

        None
    }

    // On v2 systems, the leaf cgroup that controls this process; computed once.
    static CG2_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();

    /// Reads a setting from the cgroups v2 file `cg2_fname` or, on v1 systems, from
    /// `/sys/fs/cgroup/<cg1_path>`.
    ///
    /// On v2 the lowest cgroup of the process's hierarchy that has the file is used, and the value
    /// `"max"` means no limit. Returns `None` (with a warning) when the value is absent, unlimited,
    /// unreadable or malformed.
    pub fn read_setting_v1v2_as<T: FromStr>(cg1_path: String, cg2_fname: String) -> Option<T> {
        // A failure to read /proc/self/cgroup counts as "not v2".
        let cg2_path = CG2_PATH.get_or_init(|| cgroup2_path_my_pid().ok().flatten());

        if let Some(cg2_path) = cg2_path {
            // this is a v2 system
            let line = match locate_lowest_cgroup2(cg2_path.clone(), cg2_fname.clone())
                .ok_or(())
                .and_then(|p| read_first_line(&p).map_err(|_| ()))
            {
                Ok(l) => l,
                Err(()) => {
                    log_warn!(engine_logger(), "Could not read cgroups v2 file ({}).", cg2_fname);
                    return None;
                }
            };
            if line.as_str() != "max" {
                match lexical_cast::<T>(line.as_str()) {
                    Ok(v) => return Some(v),
                    Err(_) => {
                        log_warn!(
                            engine_logger(),
                            "Malformed cgroups file ({}) contents.",
                            cg2_fname
                        );
                    }
                }
            }
            return None;
        }

        // try cgroups v1:
        let r = read_first_line(&Path::new("/sys/fs/cgroup").join(&cg1_path))
            .and_then(|line| lexical_cast::<T>(line.as_str()));
        match r {
            Ok(v) => return Some(v),
            Err(_) => {
                log_warn!(engine_logger(), "Could not parse cgroups v1 file ({}).", cg1_path);
            }
        }

        None
    }
}

unsafe extern "C" {
    fn sysconf(name: std::ffi::c_int) -> std::ffi::c_long;
}

#[cfg(target_os = "linux")]
const _SC_PAGESIZE: std::ffi::c_int = 30;
#[cfg(target_os = "linux")]
const _SC_PHYS_PAGES: std::ffi::c_int = 85;
#[cfg(target_os = "linux")]
const _SC_NPROCESSORS_ONLN: std::ffi::c_int = 84;
#[cfg(target_os = "macos")]
const _SC_PAGESIZE: std::ffi::c_int = 29;
#[cfg(target_os = "macos")]
const _SC_PHYS_PAGES: std::ffi::c_int = 200;
#[cfg(target_os = "macos")]
const _SC_NPROCESSORS_ONLN: std::ffi::c_int = 58;

/// Returns the physical memory of the machine in bytes, from `sysconf(3)`.
fn get_machine_memory_from_sysconf() -> u64 {
    // SAFETY: sysconf has no preconditions.
    unsafe { sysconf(_SC_PAGESIZE) as u64 * sysconf(_SC_PHYS_PAGES) as usize as u64 }
}

/// Returns the memory the kernel keeps free (`vm.min_free_kbytes`) in bytes, or 0 if unknown.
fn kernel_memory_reservation() -> usize {
    match crate::engine::util::read_first_line::read_first_line_as::<usize>(std::path::Path::new(
        "/proc/sys/vm/min_free_kbytes",
    )) {
        Ok(v) => v * 1024,
        Err(_) => 0,
    }
}

/// Returns the memory to give the shards out of `available_memory`.
///
/// The kernel's reservation and the OS reserve (`c.reserve_memory`, by default the larger of
/// 1.5 GiB and 7% of memory, times `panic_factor`, plus the per-shard extra) are subtracted; at
/// least 500 MB is always granted. With `c.total_memory`, that amount (minus the per-shard extra)
/// is returned instead, if it fits.
///
/// # Errors
/// Fails if `c.total_memory` is smaller than the per-shard reserve or larger than the memory
/// available.
pub fn calculate_memory(
    c: &Configuration,
    mut available_memory: usize,
    panic_factor: f32,
) -> Result<usize, ExceptionPtr> {
    let kernel_reservation = kernel_memory_reservation();
    if kernel_reservation >= 200_000_000 {
        // The standard setting is sqrt(mem)*128. This is 128MB at 1TB RAM. With 64kB pages and transparent hugepages,
        // the kernel increases this significantly, wasting memory.
        log_warn!(
            engine_logger(),
            "Kernel memory reservation (/proc/sys/vm/min_free_kbytes) unexpectedly high ({}), check your configuration",
            kernel_reservation
        );
    }
    available_memory = available_memory.wrapping_sub(kernel_reservation);
    let default_reserve_memory = ((1536usize * 1024 * 1024)
        .max((0.07 * available_memory as f64) as usize) as f64
        * panic_factor as f64) as usize;
    let mut reserve = c.reserve_memory.unwrap_or(default_reserve_memory);
    let reserve_additional = c.reserve_additional_memory_per_shard * c.cpus;
    reserve += reserve_additional;
    let min_memory: usize = 500_000_000;
    if available_memory >= reserve + min_memory {
        available_memory -= reserve;
    } else {
        // Allow starting up even in low memory configurations (e.g. 2GB boot2docker VM)
        available_memory = min_memory;
    }
    let Some(total_memory) = c.total_memory else {
        return Ok(available_memory);
    };
    if total_memory < reserve_additional {
        return Err(make_exception_ptr(RuntimeError::new(format!(
            "insufficient total memory: reserve {} total {}",
            reserve_additional, total_memory
        ))));
    }
    let needed_memory = total_memory - reserve_additional;
    if needed_memory > available_memory {
        return Err(make_exception_ptr(RuntimeError::new(format!(
            "insufficient physical memory: needed {} available {}",
            needed_memory, available_memory
        ))));
    }
    Ok(needed_memory)
}

impl IoQueueTopology {
    /// Returns an empty topology.
    pub fn new() -> Self {
        Self {
            queues: Vec::new(),
            shard_to_group: Vec::new(),
            shards_in_group: Vec::new(),
            groups: std::cell::UnsafeCell::new(Vec::new()),
            lock: crate::engine::util::spinlock::util::Spinlock::new(),
        }
    }

    /// Takes the contents of `o`, leaving it empty; the lock is new.
    pub fn take_from(o: &mut IoQueueTopology) -> Self {
        Self {
            queues: std::mem::take(&mut o.queues),
            shard_to_group: std::mem::take(&mut o.shard_to_group),
            shards_in_group: std::mem::take(&mut o.shards_in_group),
            groups: std::mem::take(&mut o.groups),
            lock: crate::engine::util::spinlock::util::Spinlock::new(), // unused until now, so just initialize
        }
    }
}

impl Default for IoQueueTopology {
    fn default() -> Self {
        Self::new()
    }
}




mod without_hwloc {
    use super::*;

    // Without hwloc the number of I/O groups cannot be tuned: all shards share one group.
    fn allocate_io_queues(_c: &Configuration, cpus: &[Cpu]) -> IoQueueTopology {
        let mut ret = IoQueueTopology::new();

        let nr_cpus = cpus.len() as u32;
        ret.queues.resize_with(nr_cpus as usize, || std::cell::UnsafeCell::new(None));
        ret.shard_to_group.resize(nr_cpus as usize, 0);
        ret.shards_in_group.resize(1, 0);
        ret.groups.get_mut().resize_with(1, || None);

        for shard in 0..nr_cpus {
            ret.shard_to_group[shard as usize] = 0;
            ret.shards_in_group[0] += 1;
        }
        ret
    }

    /// Decides the CPUs and memory of every shard and the layout of the I/O queues.
    ///
    /// Each CPU of `c.cpu_set` becomes one shard with an equal share of the usable memory (see
    /// [`calculate_memory`]), at most 64 GiB per shard so that addresses fit the allocator's
    /// 36-bit layout.
    ///
    /// # Errors
    /// Fails if more shards are asked for than `c.cpu_set` has CPUs, if none are, or if the
    /// requested memory exceeds what is available. The shard checks are those of the hwloc
    /// planner (the reference's default build), whose topology is restricted to `c.cpu_set`.
    pub fn allocate(c: &mut Configuration) -> Result<Resources, ExceptionPtr> {
        let mut ret = Resources::default();

        let procs = c.cpus;
        let available_procs = c.cpu_set.len();
        if procs > available_procs {
            return Err(make_exception_ptr(RuntimeError::new(format!(
                "insufficient processing units: needed {} available {}",
                procs, available_procs
            ))));
        }
        if procs == 0 {
            return Err(make_exception_ptr(RuntimeError::new(
                "number of processing units must be positive".to_string(),
            )));
        }

        let available_memory = get_machine_memory_from_sysconf() as usize;
        let mem = calculate_memory(c, available_memory, 1.0)?;
        ret.cpus.reserve(procs);
        // Limit each shard's memory so that its addresses fit in 36 bits (the allocator's layout).
        const MAX_MEM_PER_PROC: usize = 1usize << 36;
        let mem_per_proc = (mem / procs).min(MAX_MEM_PER_PROC);
        for &cpuid in &c.cpu_set {
            ret.cpus
                .push(Cpu { cpu_id: cpuid, mem: vec![Memory { bytes: mem_per_proc, nodeid: 0 }] });
        }

        let t = allocate_io_queues(c, &ret.cpus);
        ret.ioq_topology.entry(0).or_insert(t);
        Ok(ret)
    }

    /// Returns the number of processing units (hardware threads) available to the process.
    pub fn nr_processing_units(_c: &mut Configuration) -> u32 {
        // SAFETY: sysconf has no preconditions.
        unsafe { sysconf(_SC_NPROCESSORS_ONLN) as u32 }
    }
}

pub use without_hwloc::{allocate, nr_processing_units};
