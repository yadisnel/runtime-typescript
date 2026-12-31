//! Core count, pinning and memory per core, from fixtures of the files the runtime reads:
//! the affinity mask, cgroup v2 `cpu.max` and `memory.max`, the cgroup v1 quota, `/proc/meminfo` and the NUMA nodes.

use std::path::{Path, PathBuf};

use rt_runtime::cores::{
    CoresError, Machine, Request, cgroup_v1_memory_limit, cgroup_v1_quota, cgroup_v2_quota, meminfo_total,
    memory_limit, parse_cpu_list, plan,
};

const GIB: u64 = 1 << 30;

/// A temporary root with the given files, removed on drop.
struct Root(PathBuf);

impl Root {
    fn new(tag: &str, files: &[(&str, &str)]) -> Root {
        let dir = std::env::temp_dir().join(format!("rt-cores-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in files {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().expect("a parent")).expect("dir");
            std::fs::write(file, text).expect("file");
        }
        Root(dir)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const MEMINFO: &str = "MemTotal:       16777216 kB\nMemFree:         1000 kB\n";

fn machine(mask: &[u32], quota: Option<u32>) -> Machine {
    Machine { mask: mask.to_vec(), cpu_quota: quota, memory_total: 16 * GIB, memory_limit: None, nodes: Vec::new() }
}

#[test]
fn cpu_lists_with_ranges_and_holes() {
    assert_eq!(parse_cpu_list("0-3"), Ok(vec![0, 1, 2, 3]));
    assert_eq!(parse_cpu_list("0-1,4,6-7\n"), Ok(vec![0, 1, 4, 6, 7]));
    assert_eq!(parse_cpu_list(""), Ok(vec![]));
    for bad in ["a", "3-1", "1-", "-2", "1,,2"] {
        assert!(matches!(parse_cpu_list(bad), Err(CoresError::Parse(_))), "{bad}");
    }
}

#[test]
fn cgroup_quotas_round_up() {
    assert_eq!(cgroup_v2_quota("max 100000\n"), Ok(None));
    assert_eq!(cgroup_v2_quota("250000 100000\n"), Ok(Some(3)));
    assert_eq!(cgroup_v2_quota("100000 100000"), Ok(Some(1)));
    // A quota below one period still leaves one core.
    assert_eq!(cgroup_v2_quota("1000 100000"), Ok(Some(1)));
    assert_eq!(cgroup_v1_quota("-1\n", "100000\n"), Ok(None));
    assert_eq!(cgroup_v1_quota("150000", "100000"), Ok(Some(2)));
    for bad in ["", "max", "x 100000", "100 0", "100 y"] {
        assert!(cgroup_v2_quota(bad).is_err(), "{bad}");
    }
    assert!(cgroup_v1_quota("x", "100000").is_err());
    assert!(cgroup_v1_quota("100", "0").is_err());
}

#[test]
fn memory_files() {
    assert_eq!(memory_limit("max\n"), Ok(None));
    assert_eq!(memory_limit("2147483648\n"), Ok(Some(2 * GIB)));
    assert!(memory_limit("lots").is_err());
    // cgroup v1 writes a page-rounded i64::MAX when there is no limit.
    assert_eq!(cgroup_v1_memory_limit("9223372036854771712\n"), Ok(None));
    assert_eq!(cgroup_v1_memory_limit("1073741824"), Ok(Some(GIB)));
    assert!(cgroup_v1_memory_limit("-").is_err());
    assert_eq!(meminfo_total(MEMINFO), Ok(16 * GIB));
    assert!(meminfo_total("MemFree: 1 kB\n").is_err());
    assert!(meminfo_total("MemTotal: many kB\n").is_err());
}

#[test]
fn reads_cgroup_v2() {
    let root = Root::new(
        "v2",
        &[
            ("proc/self/cgroup", "0::/app.slice/rt.service\n"),
            ("sys/fs/cgroup/app.slice/rt.service/cpu.max", "250000 100000\n"),
            ("sys/fs/cgroup/app.slice/rt.service/memory.max", "4294967296\n"),
            ("proc/meminfo", MEMINFO),
            ("sys/devices/system/node/node0/cpulist", "0-3\n"),
            ("sys/devices/system/node/node1/cpulist", "4-7\n"),
            ("sys/devices/system/node/possible", "0-1\n"),
        ],
    );
    let m = Machine::read(root.path(), (0..8).collect(), no_kernel).expect("machine");
    assert_eq!(m.cpu_quota, Some(3));
    assert_eq!(m.memory_limit, Some(4 * GIB));
    assert_eq!(m.memory_total, 16 * GIB);
    assert_eq!(m.nodes, vec![(0, vec![0, 1, 2, 3]), (1, vec![4, 5, 6, 7])]);
}

#[test]
fn reads_cgroup_v1_when_v2_is_absent() {
    let root = Root::new(
        "v1",
        &[
            ("proc/self/cgroup", "11:memory:/docker/abc\n4:cpu,cpuacct:/docker/abc\n1:name=systemd:/x\n"),
            ("sys/fs/cgroup/cpu,cpuacct/docker/abc/cpu.cfs_quota_us", "150000\n"),
            ("sys/fs/cgroup/cpu,cpuacct/docker/abc/cpu.cfs_period_us", "100000\n"),
            ("sys/fs/cgroup/memory/docker/abc/memory.limit_in_bytes", "1073741824\n"),
            ("proc/meminfo", MEMINFO),
        ],
    );
    let m = Machine::read(root.path(), vec![0, 1, 2, 3], no_kernel).expect("machine");
    assert_eq!(m.cpu_quota, Some(2));
    assert_eq!(m.memory_limit, Some(GIB));
    assert!(m.nodes.is_empty());
}

#[test]
fn the_smallest_limit_of_the_groups_above_holds() {
    let limits = |tag: &str, cgroup: &str, files: &[(&str, &str)]| {
        let files: Vec<_> =
            [("proc/self/cgroup", cgroup), ("proc/meminfo", MEMINFO)].iter().chain(files).copied().collect();
        let machine = Machine::read(Root::new(tag, &files).path(), vec![0, 1, 2, 3], no_kernel).expect("a machine");
        (machine.cpu_quota, machine.memory_limit)
    };
    let slice = [
        ("sys/fs/cgroup/app.slice/memory.max", "1073741824\n"),
        ("sys/fs/cgroup/app.slice/cpu.max", "300000 100000\n"),
        ("sys/fs/cgroup/app.slice/rt.service/memory.max", "max\n"),
        ("sys/fs/cgroup/app.slice/rt.service/cpu.max", "200000 100000\n"),
    ];
    assert_eq!(limits("slice", "0::/app.slice/rt.service\n", &slice), (Some(2), Some(GIB)));
    // The memory controller of the first version, in a container that sees its own group at the mount.
    let both = [
        ("sys/fs/cgroup/memory/memory.limit_in_bytes", "2147483648\n"),
        ("sys/fs/cgroup/cpu/cpu.cfs_quota_us", "100000\n"),
        ("sys/fs/cgroup/cpu/cpu.cfs_period_us", "100000\n"),
    ];
    let lines = "5:memory:/docker/abc\n4:cpu:/docker/abc\n0::/docker/abc\n";
    assert_eq!(limits("both", lines, &both), (Some(1), Some(2 * GIB)));
    // A group out of the namespace of the process.
    let outside = [("sys/fs/cgroup/memory.max", "1073741824\n")];
    assert_eq!(limits("outside", "0::/../../other\n", &outside), (None, Some(GIB)));
}

#[test]
fn reads_a_machine_without_cgroup_limits() {
    let root = Root::new(
        "none",
        &[
            ("proc/self/cgroup", "0::/\n"),
            ("sys/fs/cgroup/cpu.max", "max 100000\n"),
            ("sys/fs/cgroup/memory.max", "max\n"),
            ("proc/meminfo", MEMINFO),
        ],
    );
    let m = Machine::read(root.path(), vec![0, 1], no_kernel).expect("machine");
    assert_eq!((m.cpu_quota, m.memory_limit), (None, None));
    // No cgroup file at all (a process outside any cgroup hierarchy the runtime knows).
    let bare = Root::new("bare", &[("proc/meminfo", MEMINFO)]);
    let m = Machine::read(bare.path(), vec![0], no_kernel).expect("machine");
    assert_eq!((m.cpu_quota, m.memory_limit), (None, None));
    // Without /proc, as in an empty root, the kernel says how much memory there is.
    let m = Machine::read(Path::new("/nonexistent-rt-root"), vec![0], || 5 * GIB).expect("machine");
    assert_eq!((m.memory_total, m.memory_limit), (5 * GIB, None));
    // A malformed cgroup file is an error.
    let broken = Root::new(
        "broken",
        &[("proc/self/cgroup", "0::/\n"), ("sys/fs/cgroup/cpu.max", "lots\n"), ("proc/meminfo", MEMINFO)],
    );
    assert!(matches!(Machine::read(broken.path(), vec![0], no_kernel), Err(CoresError::Parse(_))));
}

/// The fixtures say their memory.
fn no_kernel() -> u64 {
    panic!("`proc/meminfo` says it")
}

#[test]
fn the_core_count_is_the_mask_capped_by_the_quota() {
    let p = plan(&machine(&[0, 1, 2, 3, 4, 5, 6, 7], Some(3)), &Request::default()).expect("plan");
    assert_eq!(p.cores, 3);
    let p = plan(&machine(&[0, 1, 2, 3], None), &Request::default()).expect("plan");
    assert_eq!(p.cores, 4);
    // A quota larger than the mask keeps the mask.
    let p = plan(&machine(&[0, 1], Some(16)), &Request::default()).expect("plan");
    assert_eq!(p.cores, 2);
    assert!(matches!(plan(&machine(&[], None), &Request::default()), Err(CoresError::NoCpus)));
}

#[test]
fn rt_cores_and_the_builder_override_the_default() {
    let m = machine(&[0, 1, 2, 3, 4, 5, 6, 7], Some(2));
    let env = Request { rt_cores: Some("6".into()), ..Request::default() };
    assert_eq!(plan(&m, &env).expect("plan").cores, 6);
    // The builder wins over RT_CORES.
    let both = Request { cores: 5, rt_cores: Some("6".into()), ..Request::default() };
    assert_eq!(plan(&m, &both).expect("plan").cores, 5);
    // Above the mask: capped, and the request is kept for the log line.
    let many = plan(&m, &Request { cores: 64, ..Request::default() }).expect("plan");
    assert_eq!((many.cores, many.capped_from), (8, Some(64)));
    for bad in ["", "zero", "-1", "0"] {
        let r = Request { rt_cores: Some(bad.into()), ..Request::default() };
        assert!(matches!(plan(&m, &r), Err(CoresError::BadRtCores(_))), "{bad:?}");
    }
}

#[test]
fn pinning_follows_the_mask_with_holes_and_can_be_off() {
    let mut m = machine(&[0, 1, 4, 6, 7], None);
    m.nodes = vec![(0, vec![0, 1, 2, 3]), (1, vec![4, 5, 6, 7])];
    let p = plan(&m, &Request::default()).expect("plan");
    assert_eq!(p.cpus, vec![Some(0), Some(1), Some(4), Some(6), Some(7)]);
    assert_eq!(p.nodes, vec![Some(0), Some(0), Some(1), Some(1), Some(1)]);
    assert!(p.pinned(2) && !p.pinned(9));
    let off = plan(&m, &Request { pin: Some(false), ..Request::default() }).expect("plan");
    assert_eq!(off.cpus, vec![None; 5]);
    assert!(!off.pinned(0));
    // One node: no node per core.
    let single = plan(&machine(&[0, 1], None), &Request::default()).expect("plan");
    assert_eq!(single.nodes, vec![None, None]);
}

#[test]
fn memory_per_core_leaves_a_reserve_and_follows_the_limit() {
    // 16 GiB, 10 % reserve, 4 cores.
    let p = plan(&machine(&[0, 1, 2, 3], None), &Request::default()).expect("plan");
    assert_eq!(p.memory_per_core, 16 * GIB * 9 / 10 / 4);
    // memory.max below the machine's memory caps it.
    let mut limited = machine(&[0, 1, 2, 3], None);
    limited.memory_limit = Some(4 * GIB);
    assert_eq!(plan(&limited, &Request::default()).expect("plan").memory_per_core, 4 * GIB * 9 / 10 / 4);
    // The override wins while it fits in the memory the process may use.
    let r = Request { memory_per_core: Some(GIB), ..Request::default() };
    assert_eq!(plan(&limited, &r).expect("plan").memory_per_core, GIB);
    let too_much = Request { memory_per_core: Some(2 * GIB), ..Request::default() };
    assert!(matches!(plan(&limited, &too_much), Err(CoresError::Memory { .. })));
    let zero = Request { memory_per_core: Some(0), ..Request::default() };
    assert!(matches!(plan(&limited, &zero), Err(CoresError::Memory { .. })));
}

#[test]
fn errors_read_as_sentences() {
    assert_eq!(CoresError::NoCpus.to_string(), "the affinity mask has no CPU");
    assert_eq!(
        CoresError::BadRtCores("x".into()).to_string(),
        "RT_CORES is `x`: give a whole number of cores, at least 1"
    );
    assert_eq!(
        CoresError::Memory { per_core: 3, cores: 2, available: 5 }.to_string(),
        "memory per core of 3 bytes on 2 cores does not fit in the 5 bytes the process may use"
    );
    assert_eq!(CoresError::Parse("cpu.max: `x`".into()).to_string(), "cannot read cpu.max: `x`");
    assert_eq!(CoresError::Io("proc/meminfo: gone".into()).to_string(), "cannot read proc/meminfo: gone");
}
