//! The builder's defaults, overrides and errors, and the engine options a runtime starts with (002 FR-007, FR-008,
//! FR-024, contract api-rt-runtime.md). The machine is a fixture, so these run on any host; `tests/builder.rs` starts
//! real runtimes on Linux.

use std::time::Duration;

use rt_runtime::cores::{CoresError, Machine};
use rt_runtime::{Backend, Runtime, StartError};

const GIB: u64 = 1 << 30;

fn machine(cpus: u32) -> Machine {
    Machine {
        mask: (0..cpus).collect(),
        cpu_quota: None,
        memory_total: 16 * GIB,
        memory_limit: None,
        nodes: Vec::new(),
    }
}

#[test]
fn defaults_follow_the_data_model() {
    let rt = Runtime::builder().build_on(&machine(8), None).expect("runtime");
    assert_eq!(rt.cores(), 8);
    assert!(rt.plan().pinned(7));
    assert_eq!(rt.plan().memory_per_core, 16 * GIB * 9 / 10 / 8);
    assert_eq!(rt.backend(), None);
    assert_eq!(rt.blocking_threads(), 16);
    assert_eq!(rt.blocking_queue(), 1024);
    assert_eq!(rt.task_quota(), Duration::from_micros(500));
    // Few cores still get four blocking threads.
    let small = Runtime::builder().build_on(&machine(1), None).expect("runtime");
    assert_eq!(small.blocking_threads(), 4);
}

#[test]
fn every_setting_of_the_builder_is_kept() {
    let rt = Runtime::builder()
        .cores(2)
        .pin(false)
        .memory_per_core(GIB)
        .reactor_backend(Backend::Epoll)
        .blocking(3, 7)
        .task_quota(Duration::from_millis(2))
        .build_on(&machine(8), Some("6".into()))
        .expect("runtime");
    assert_eq!(rt.cores(), 2);
    assert!(!rt.plan().pinned(0));
    assert_eq!(rt.plan().memory_per_core, GIB);
    assert_eq!(rt.backend(), Some(Backend::Epoll));
    assert_eq!((rt.blocking_threads(), rt.blocking_queue()), (3, 7));
    assert_eq!(rt.task_quota(), Duration::from_millis(2));
    // RT_CORES applies when the builder leaves the count at 0.
    let env = Runtime::builder().cores(0).build_on(&machine(8), Some("6".into())).expect("runtime");
    assert_eq!(env.cores(), 6);
}

#[test]
fn backends_have_the_engine_names() {
    assert_eq!(Backend::IoUring.name(), "io_uring");
    assert_eq!(Backend::Epoll.name(), "epoll");
    assert_eq!(Backend::LinuxAio.name(), "linux-aio");
    assert_eq!(Backend::ALL, [Backend::IoUring, Backend::Epoll, Backend::LinuxAio]);
}

#[test]
fn build_errors() {
    let none = Machine { mask: vec![], ..machine(1) };
    assert_eq!(Runtime::builder().build_on(&none, None).err(), Some(StartError::NoCpus));
    let err = Runtime::builder().memory_per_core(16 * GIB).build_on(&machine(2), None).err();
    assert!(matches!(err, Some(StartError::Memory { cores: 2, .. })), "{err:?}");
    let err = Runtime::builder().build_on(&machine(2), Some("many".into())).err();
    assert_eq!(err, Some(StartError::Environment(CoresError::BadRtCores("many".into()))));
    assert_eq!(StartError::NoCpus.to_string(), "the runtime cannot start: the affinity mask has no CPU");
    assert_eq!(
        StartError::Environment(CoresError::BadRtCores("x".into())).to_string(),
        "the runtime cannot start: RT_CORES is `x`: give a whole number of cores, at least 1"
    );
    assert!(
        StartError::Memory { per_core: 1, cores: 2, available: 1 }
            .to_string()
            .starts_with("the runtime cannot start: memory per core")
    );
}

#[test]
fn the_engine_starts_with_the_runtime_options_only() {
    let mut m = machine(8);
    m.mask = vec![0, 2, 4, 6, 8, 10];
    let rt = Runtime::builder().cores(3).memory_per_core(GIB).build_on(&m, None).expect("runtime");
    assert_eq!(
        rt.engine_args("prog"),
        ["prog", "--smp=3", "--cpuset=0,2,4", "--memory=3221225472", "--task-quota-ms=0.5"]
    );
    let rt = Runtime::builder()
        .cores(2)
        .pin(false)
        .memory_per_core(GIB)
        .reactor_backend(Backend::LinuxAio)
        .task_quota(Duration::from_micros(250))
        .build_on(&m, None)
        .expect("runtime");
    assert_eq!(
        rt.engine_args("prog"),
        [
            "prog",
            "--smp=2",
            "--thread-affinity=false",
            "--memory=2147483648",
            "--task-quota-ms=0.25",
            "--reactor-backend=linux-aio"
        ]
    );
}
