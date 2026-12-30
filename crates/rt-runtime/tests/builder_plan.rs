//! The builder's defaults, overrides and errors, and the engine options a runtime starts with (002 FR-007, FR-008,
//! FR-024, contract api-rt-runtime.md). The machine is a fixture, so these run on any host; `tests/builder.rs` starts
//! real runtimes on Linux.

use std::time::Duration;

use rt_runtime::backend::Probe;
use rt_runtime::cores::{CoresError, Machine};
use rt_runtime::{Backend, Environment, ListenOptions, Runtime, StartError, Steer};

const GIB: u64 = 1 << 30;

/// An environment with a kernel that has `io_uring` and the given `RT_CORES`.
fn env(rt_cores: Option<&str>) -> Environment {
    Environment {
        rt_cores: rt_cores.map(str::to_owned),
        rt_reactor: None,
        probe: Probe { kernel: Some((6, 8)), io_uring: true },
    }
}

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
    let rt = Runtime::builder().build_on(&machine(8), &env(None)).expect("runtime");
    assert_eq!(rt.cores(), 8);
    assert!(rt.plan().pinned(7));
    assert_eq!(rt.plan().memory_per_core, 16 * GIB * 9 / 10 / 8);
    assert_eq!(rt.backend().backend, Backend::IoUring);
    assert_eq!(rt.blocking_threads(), 16);
    assert_eq!(rt.blocking_queue(), 1024);
    assert_eq!(rt.task_quota(), Duration::from_micros(500));
    assert_eq!(rt.stall_threshold(), Duration::from_millis(50));
    // Few cores still get four blocking threads.
    let small = Runtime::builder().build_on(&machine(1), &env(None)).expect("runtime");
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
        .build_on(&machine(8), &env(Some("6")))
        .expect("runtime");
    assert_eq!(rt.cores(), 2);
    assert!(!rt.plan().pinned(0));
    assert_eq!(rt.plan().memory_per_core, GIB);
    assert_eq!(rt.backend().backend, Backend::Epoll);
    assert_eq!((rt.blocking_threads(), rt.blocking_queue()), (3, 7));
    assert_eq!(rt.task_quota(), Duration::from_millis(2));
    // RT_CORES applies when the builder leaves the count at 0.
    let from_env = Runtime::builder().cores(0).build_on(&machine(8), &env(Some("6"))).expect("runtime");
    assert_eq!(from_env.cores(), 6);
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
    assert_eq!(Runtime::builder().build_on(&none, &env(None)).err(), Some(StartError::NoCpus));
    let err = Runtime::builder().memory_per_core(16 * GIB).build_on(&machine(2), &env(None)).err();
    assert!(matches!(err, Some(StartError::Memory { cores: 2, .. })), "{err:?}");
    let err = Runtime::builder().build_on(&machine(2), &env(Some("many"))).err();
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
    let rt = Runtime::builder().cores(3).memory_per_core(GIB).build_on(&m, &env(None)).expect("runtime");
    assert_eq!(
        rt.engine_args("prog"),
        [
            "prog",
            "--smp=3",
            "--cpuset=0,2,4",
            "--memory=3221225472",
            "--task-quota-ms=0.5",
            "--blocked-reactor-notify-ms=50",
            "--reactor-backend=io_uring",
            "--mbind=false",
            "--default-log-level=warn",
            "--logger-log-level=rt=info"
        ]
    );
    let rt = Runtime::builder()
        .cores(2)
        .pin(false)
        .memory_per_core(GIB)
        .reactor_backend(Backend::LinuxAio)
        .task_quota(Duration::from_micros(250))
        .stall_threshold(Duration::from_millis(200))
        .quiet(true)
        .build_on(&m, &env(None))
        .expect("runtime");
    assert_eq!(
        rt.engine_args("prog"),
        [
            "prog",
            "--smp=2",
            "--thread-affinity=false",
            "--memory=2147483648",
            "--task-quota-ms=0.25",
            "--blocked-reactor-notify-ms=200",
            "--reactor-backend=linux-aio",
            "--mbind=false",
            "--default-log-level=warn",
            "--logger-log-level=rt=warn"
        ]
    );
}

#[test]
fn rt_reactor_reaches_the_engine_and_a_bad_one_stops_the_build() {
    let forced = Environment { rt_reactor: Some("epoll".into()), ..env(None) };
    let rt = Runtime::builder().build_on(&machine(2), &forced).expect("runtime");
    assert_eq!(rt.backend().line(), "reactor backend epoll: RT_REACTOR asks for it");
    assert!(rt.engine_args("prog").contains(&"--reactor-backend=epoll".to_owned()));
    let bad = Environment { rt_reactor: Some("uring".into()), ..env(None) };
    let err = Runtime::builder().build_on(&machine(2), &bad).expect_err("error");
    assert_eq!(err.to_string(), "the runtime cannot start: RT_REACTOR is `uring`: use io_uring, epoll or linux-aio");
}

#[test]
fn listen_options_default_to_a_backlog_of_4096_steered_by_cpu() {
    let options = ListenOptions::default();
    assert_eq!(options.backlog, 4096);
    assert_eq!(options.steer, Steer::Cpu);
    assert_eq!(Steer::Hash.name(), "hash");
    assert_eq!(Steer::Cpu.name(), "cpu");
}
