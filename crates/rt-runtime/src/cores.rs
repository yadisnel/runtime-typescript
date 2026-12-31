//! How many cores the runtime starts, where each one runs and how much memory it gets.
//!
//! [`Machine::read`] gathers what the kernel says under a root folder (`/` in production, a fixture in the tests): the
//! cgroup v2 `cpu.max` and `memory.max` of the process's cgroup, or the cgroup v1 quota and memory limit when v2 is
//! absent, `/proc/meminfo` and the CPUs of each NUMA node. The affinity mask comes from the caller. [`plan`] turns that
//! and the [`Request`] of the builder and of `RT_CORES` into a [`Plan`] without any I/O.

use std::fmt;
use std::path::Path;

/// The share of the memory the process may use that the cores get, in percent; the rest stays for the system.
const MEMORY_FOR_CORES_PERCENT: u128 = 90;

/// What cgroup v1 writes in `memory.limit_in_bytes` when there is no limit: `i64::MAX` rounded down to a 4 KiB page.
const CGROUP_V1_NO_LIMIT: u64 = 0x7fff_ffff_ffff_f000;

/// An error of reading the machine or of planning the cores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoresError {
    /// The affinity mask is empty.
    NoCpus,
    /// `RT_CORES` is not a whole number of at least 1.
    BadRtCores(String),
    /// The memory per core does not fit, or is zero.
    Memory {
        /// The memory per core asked for, in bytes.
        per_core: u64,
        /// The number of cores.
        cores: u32,
        /// The memory the process may use, in bytes.
        available: u64,
    },
    /// A file the runtime reads has an unexpected content: the file and the content.
    Parse(String),
    /// A file the runtime needs cannot be read: the file and the error.
    Io(String),
}

impl fmt::Display for CoresError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCpus => write!(f, "the affinity mask has no CPU"),
            Self::BadRtCores(value) => write!(f, "RT_CORES is `{value}`: give a whole number of cores, at least 1"),
            Self::Memory { per_core, cores, available } => write!(
                f,
                "memory per core of {per_core} bytes on {cores} cores does not fit in the {available} bytes the process \
                 may use"
            ),
            Self::Parse(what) | Self::Io(what) => write!(f, "cannot read {what}"),
        }
    }
}

impl std::error::Error for CoresError {}

fn parse_error(file: &str, text: &str) -> CoresError {
    CoresError::Parse(format!("{file}: `{}`", text.trim()))
}

fn number<T: std::str::FromStr>(file: &str, text: &str) -> Result<T, CoresError> {
    text.trim().parse().map_err(|_| parse_error(file, text))
}

/// Parses a CPU list of the kernel (`0-3,6,8-9`) into its CPUs in order.
///
/// # Errors
///
/// [`CoresError::Parse`] for an item that is not a number or an ascending range.
pub fn parse_cpu_list(text: &str) -> Result<Vec<u32>, CoresError> {
    let text = text.trim();
    let mut cpus = Vec::new();
    if text.is_empty() {
        return Ok(cpus);
    }
    for item in text.split(',') {
        let (first, last): (u32, u32) = item.split_once('-').map_or_else(
            || number("cpu list", item).map(|cpu| (cpu, cpu)),
            |(a, b)| Ok((number("cpu list", a)?, number("cpu list", b)?)),
        )?;
        if first > last {
            return Err(parse_error("cpu list", text));
        }
        cpus.extend(first..=last);
    }
    Ok(cpus)
}

/// Cores allowed by a quota of `quota` microseconds per `period`: the quotient rounded up, at least 1.
fn cores_of_quota(file: &str, quota: u64, period: u64) -> Result<u32, CoresError> {
    if period == 0 {
        return Err(parse_error(file, "period 0"));
    }
    Ok(u32::try_from(quota.div_ceil(period).max(1)).unwrap_or(u32::MAX))
}

/// The cores allowed by a cgroup v2 `cpu.max` (`max 100000` or `250000 100000`), or `None` without a quota.
///
/// # Errors
///
/// [`CoresError::Parse`] for content of another shape or a zero period.
pub fn cgroup_v2_quota(cpu_max: &str) -> Result<Option<u32>, CoresError> {
    let mut words = cpu_max.split_whitespace();
    let (Some(quota), Some(period), None) = (words.next(), words.next(), words.next()) else {
        return Err(parse_error("cpu.max", cpu_max));
    };
    let period = number("cpu.max", period)?;
    if quota == "max" {
        return Ok(None);
    }
    cores_of_quota("cpu.max", number("cpu.max", quota)?, period).map(Some)
}

/// The cores allowed by cgroup v1 `cpu.cfs_quota_us` and `cpu.cfs_period_us`, or `None` when the quota is `-1`.
///
/// # Errors
///
/// [`CoresError::Parse`] for a value that is not a number or a zero period.
pub fn cgroup_v1_quota(quota_us: &str, period_us: &str) -> Result<Option<u32>, CoresError> {
    let quota: i64 = number("cpu.cfs_quota_us", quota_us)?;
    let period = number("cpu.cfs_period_us", period_us)?;
    match u64::try_from(quota) {
        Ok(quota) => cores_of_quota("cpu.cfs_period_us", quota, period).map(Some),
        Err(_) => Ok(None),
    }
}

/// The limit of a cgroup v2 `memory.max` in bytes, or `None` for `max`.
///
/// # Errors
///
/// [`CoresError::Parse`] for a value that is neither `max` nor a number.
pub fn memory_limit(memory_max: &str) -> Result<Option<u64>, CoresError> {
    if memory_max.trim() == "max" { Ok(None) } else { number("memory.max", memory_max).map(Some) }
}

/// The limit of a cgroup v1 `memory.limit_in_bytes`, or `None` for the value that means no limit.
///
/// # Errors
///
/// [`CoresError::Parse`] for a value that is not a number.
pub fn cgroup_v1_memory_limit(limit_in_bytes: &str) -> Result<Option<u64>, CoresError> {
    let limit = number("memory.limit_in_bytes", limit_in_bytes)?;
    Ok((limit < CGROUP_V1_NO_LIMIT).then_some(limit))
}

/// The machine's memory in bytes, from the `MemTotal` line of `/proc/meminfo`.
///
/// # Errors
///
/// [`CoresError::Parse`] without that line or with a value that is not a number of kilobytes.
pub fn meminfo_total(meminfo: &str) -> Result<u64, CoresError> {
    let line =
        meminfo.lines().find(|l| l.starts_with("MemTotal:")).ok_or_else(|| parse_error("meminfo", "no MemTotal"))?;
    let kib: u64 = number("meminfo", line.trim_start_matches("MemTotal:").trim().trim_end_matches("kB"))?;
    Ok(kib * 1024)
}

/// What the runtime knows of the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine {
    /// The CPUs of the affinity mask, in order.
    pub mask: Vec<u32>,
    /// The cores the cgroup CPU quota allows, if there is a quota.
    pub cpu_quota: Option<u32>,
    /// The machine's memory in bytes.
    pub memory_total: u64,
    /// The cgroup memory limit in bytes, if there is one.
    pub memory_limit: Option<u64>,
    /// Each NUMA node with its CPUs; empty when the machine does not list them.
    pub nodes: Vec<(u32, Vec<u32>)>,
}

/// Reads `root/relative`, or `None` when it does not exist.
fn read_optional(root: &Path, relative: &str) -> Result<Option<String>, CoresError> {
    match std::fs::read_to_string(root.join(relative)) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(CoresError::Io(format!("{relative}: {e}"))),
    }
}

/// The cgroups of `/proc/self/cgroup`: the v2 path (`0::/path`) and the v1 paths by controller list.
fn cgroup_paths(text: &str) -> (Option<String>, Vec<(String, String)>) {
    let mut v2 = None;
    let mut v1 = Vec::new();
    for line in text.lines() {
        let mut fields = line.splitn(3, ':');
        let (Some(id), Some(controllers), Some(path)) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        let path = path.trim_start_matches('/').to_owned();
        if id == "0" && controllers.is_empty() {
            v2 = Some(path);
        } else {
            v1.push((controllers.to_owned(), path));
        }
    }
    (v2, v1)
}

/// `dir/file`, or `file` when `dir` is empty.
fn join(dir: &str, file: &str) -> String {
    if dir.is_empty() { file.to_owned() } else { format!("{dir}/{file}") }
}

/// The folders of the cgroup `path` under `mount`: its own, the ones above it, whose limits hold for it too, and the
/// mount. A container without a namespace of cgroups has its own at the mount, and the path is the one of the machine.
fn groups(mount: &str, path: &str) -> Vec<String> {
    // A group out of the namespace of the process has no folder that it sees.
    let path = if path.split('/').any(|part| part == "..") { "" } else { path };
    Path::new(path).ancestors().map(|group| join(mount, &group.to_string_lossy())).collect()
}

/// The smaller of two limits, of those that there are.
fn smaller<T: Ord>(one: Option<T>, other: Option<T>) -> Option<T> {
    one.into_iter().chain(other).min()
}

/// The folders of a cgroup v1 controller (`cpu`, `memory`), mounted at `sys/fs/cgroup/<controller list>`.
fn v1_groups(v1: &[(String, String)], controller: &str) -> Vec<String> {
    v1.iter()
        .find(|(controllers, _)| controllers.split(',').any(|c| c == controller))
        .map(|(controllers, path)| groups(&format!("sys/fs/cgroup/{controllers}"), path))
        .unwrap_or_default()
}

/// The CPU quota and the memory limit of the cgroup v2 `path`.
fn read_v2(root: &Path, path: &str) -> Result<(Option<u32>, Option<u64>), CoresError> {
    let (mut quota, mut limit) = (None, None);
    for group in groups("sys/fs/cgroup", path) {
        if let Some(text) = read_optional(root, &join(&group, "cpu.max"))? {
            quota = smaller(quota, cgroup_v2_quota(&text)?);
        }
        if let Some(text) = read_optional(root, &join(&group, "memory.max"))? {
            limit = smaller(limit, memory_limit(&text)?);
        }
    }
    Ok((quota, limit))
}

/// The CPU quota and the memory limit of the cgroup v1 controllers.
fn read_v1(root: &Path, v1: &[(String, String)]) -> Result<(Option<u32>, Option<u64>), CoresError> {
    let (mut quota, mut limit) = (None, None);
    for group in v1_groups(v1, "cpu") {
        let quota_us = read_optional(root, &join(&group, "cpu.cfs_quota_us"))?;
        let period_us = read_optional(root, &join(&group, "cpu.cfs_period_us"))?;
        if let (Some(q), Some(p)) = (quota_us, period_us) {
            quota = smaller(quota, cgroup_v1_quota(&q, &p)?);
        }
    }
    for group in v1_groups(v1, "memory") {
        if let Some(text) = read_optional(root, &join(&group, "memory.limit_in_bytes"))? {
            limit = smaller(limit, cgroup_v1_memory_limit(&text)?);
        }
    }
    Ok((quota, limit))
}

impl Machine {
    /// Reads the cgroup limits, the memory and the NUMA nodes under `root` for a process with affinity `mask`. The bytes
    /// of memory are those of `kernel_memory` when there is no `proc/meminfo`, as in an empty root.
    ///
    /// # Errors
    ///
    /// [`CoresError::Io`] when a file that exists cannot be read, [`CoresError::Parse`] for a file with an unexpected
    /// content.
    pub fn read(root: &Path, mask: Vec<u32>, kernel_memory: impl FnOnce() -> u64) -> Result<Machine, CoresError> {
        let memory_total = match read_optional(root, "proc/meminfo")? {
            Some(meminfo) => meminfo_total(&meminfo)?,
            None => kernel_memory(),
        };
        let (v2, v1) = cgroup_paths(&read_optional(root, "proc/self/cgroup")?.unwrap_or_default());
        // A machine with both versions has the controllers in the first one and a path of the second.
        let (quota, limit) = v2.map_or(Ok((None, None)), |path| read_v2(root, &path))?;
        let (old_quota, old_limit) = read_v1(root, &v1)?;
        let (cpu_quota, memory_limit) = (smaller(quota, old_quota), smaller(limit, old_limit));
        Ok(Machine { mask, cpu_quota, memory_total, memory_limit, nodes: read_nodes(root)? })
    }
}

/// The NUMA nodes of `sys/devices/system/node/node<N>/cpulist`, by node number.
fn read_nodes(root: &Path) -> Result<Vec<(u32, Vec<u32>)>, CoresError> {
    let Ok(entries) = std::fs::read_dir(root.join("sys/devices/system/node")) else {
        return Ok(Vec::new());
    };
    let mut nodes = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_prefix("node").and_then(|n| n.parse::<u32>().ok()) else {
            continue;
        };
        if let Some(list) = read_optional(root, &format!("sys/devices/system/node/{name}/cpulist"))? {
            nodes.push((id, parse_cpu_list(&list)?));
        }
    }
    nodes.sort();
    Ok(nodes)
}

/// What the builder and the environment ask for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Request {
    /// The core count of `Builder::cores`; 0 means the default.
    pub cores: u32,
    /// The value of `RT_CORES`, if set.
    pub rt_cores: Option<String>,
    /// Pinning of `Builder::pin`; on when `None`.
    pub pin: Option<bool>,
    /// The memory per core of `Builder::memory_per_core`, if set.
    pub memory_per_core: Option<u64>,
}

/// The cores the runtime starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The number of cores.
    pub cores: u32,
    /// The core count asked for when it was above the mask and was capped.
    pub capped_from: Option<u32>,
    /// The CPU each core is pinned to, or `None` with pinning off.
    pub cpus: Vec<Option<u32>>,
    /// The NUMA node of each core's CPU, when the machine has several nodes and the core is pinned.
    pub nodes: Vec<Option<u32>>,
    /// The memory each core's allocator may use, in bytes.
    pub memory_per_core: u64,
}

impl Plan {
    /// Whether core `core` is pinned to a CPU (the metric `rt_core_pinned`).
    #[must_use]
    pub fn pinned(&self, core: u32) -> bool {
        self.cpus.get(core as usize).is_some_and(Option::is_some)
    }
}

/// The core count asked for: the builder's, else `RT_CORES`, else the mask capped by the quota.
fn requested_cores(machine: &Machine, mask: u32, request: &Request) -> Result<u32, CoresError> {
    if request.cores > 0 {
        return Ok(request.cores);
    }
    if let Some(value) = &request.rt_cores {
        return match value.trim().parse::<u32>() {
            Ok(n) if n > 0 => Ok(n),
            _ => Err(CoresError::BadRtCores(value.clone())),
        };
    }
    Ok(machine.cpu_quota.map_or(mask, |quota| quota.min(mask)))
}

/// The NUMA node of `cpu`, when the machine has several nodes.
fn node_of(machine: &Machine, cpu: Option<u32>) -> Option<u32> {
    let cpu = cpu?;
    if machine.nodes.len() < 2 {
        return None;
    }
    machine.nodes.iter().find(|(_, list)| list.contains(&cpu)).map(|(id, _)| *id)
}

/// Plans the cores of `machine` for `request`.
///
/// # Errors
///
/// [`CoresError::NoCpus`] for an empty mask, [`CoresError::BadRtCores`] for an invalid `RT_CORES`, and
/// [`CoresError::Memory`] when the memory per core is zero or does not fit in the memory the process may use.
pub fn plan(machine: &Machine, request: &Request) -> Result<Plan, CoresError> {
    if machine.mask.is_empty() {
        return Err(CoresError::NoCpus);
    }
    let mask = u32::try_from(machine.mask.len()).unwrap_or(u32::MAX);
    let asked = requested_cores(machine, mask, request)?;
    let cores = asked.clamp(1, mask);
    let pin = request.pin.unwrap_or(true);
    let cpus: Vec<Option<u32>> = machine.mask.iter().take(cores as usize).map(|&cpu| pin.then_some(cpu)).collect();
    let nodes = cpus.iter().map(|&cpu| node_of(machine, cpu)).collect();
    let available = machine.memory_limit.map_or(machine.memory_total, |limit| limit.min(machine.memory_total));
    let memory_per_core = request.memory_per_core.unwrap_or_else(|| {
        let share = u128::from(available) * MEMORY_FOR_CORES_PERCENT / 100 / u128::from(cores);
        u64::try_from(share).unwrap_or(u64::MAX)
    });
    if memory_per_core == 0 || u128::from(memory_per_core) * u128::from(cores) > u128::from(available) {
        return Err(CoresError::Memory { per_core: memory_per_core, cores, available });
    }
    Ok(Plan { cores, capped_from: (asked > mask).then_some(asked), cpus, nodes, memory_per_core })
}
