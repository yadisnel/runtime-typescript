//! The choice of the reactor backend (002 FR-021, D-004): `io_uring` when `io_uring_setup` works and the kernel is 5.15
//! or later, epoll otherwise, `RT_REACTOR` and `Builder::reactor_backend` forcing one, and the line that says which and
//! why. The probe results are inputs, so these run on any host; `tests/builder.rs` starts real runtimes.

use rt_runtime::Backend;
use rt_runtime::backend::{BackendError, Choice, Probe, choose, parse_kernel_release};

const NEW: Probe = Probe { kernel: Some((6, 8)), io_uring: true };

#[test]
fn kernel_releases() {
    assert_eq!(parse_kernel_release("5.15.0-91-generic\n"), Some((5, 15)));
    assert_eq!(parse_kernel_release("6.10.14-linuxkit"), Some((6, 10)));
    assert_eq!(parse_kernel_release("6"), None);
    assert_eq!(parse_kernel_release("x.y"), None);
    assert_eq!(parse_kernel_release(""), None);
}

#[test]
fn io_uring_when_the_kernel_allows_it() {
    assert_eq!(
        choose(None, None, NEW),
        Ok(Choice { backend: Backend::IoUring, reason: "io_uring is available".into() })
    );
    let line = choose(None, None, NEW).expect("choice").line();
    assert_eq!(line, "reactor backend io_uring: io_uring is available");
}

#[test]
fn epoll_with_the_reason_otherwise() {
    let old = Probe { kernel: Some((5, 10)), io_uring: true };
    assert_eq!(
        choose(None, None, old),
        Ok(Choice { backend: Backend::Epoll, reason: "the kernel is 5.10, older than 5.15".into() })
    );
    let blocked = Probe { kernel: Some((6, 1)), io_uring: false };
    assert_eq!(
        choose(None, None, blocked).map(|c| c.reason),
        Ok("io_uring_setup fails (the kernel lacks it or a seccomp profile blocks it)".into())
    );
    let unknown = Probe { kernel: None, io_uring: true };
    assert_eq!(choose(None, None, unknown).map(|c| c.backend), Ok(Backend::Epoll));
    assert_eq!(choose(None, None, unknown).map(|c| c.reason), Ok("the kernel version cannot be read".into()));
}

#[test]
fn rt_reactor_and_the_builder_force_a_backend() {
    let old = Probe { kernel: Some((5, 4)), io_uring: false };
    assert_eq!(
        choose(Some("linux-aio"), None, old),
        Ok(Choice { backend: Backend::LinuxAio, reason: "RT_REACTOR asks for it".into() })
    );
    assert_eq!(choose(Some("epoll"), None, NEW).map(|c| c.backend), Ok(Backend::Epoll));
    assert_eq!(choose(Some(" io_uring\n"), None, NEW).map(|c| c.backend), Ok(Backend::IoUring));
    // The builder wins over RT_REACTOR.
    assert_eq!(
        choose(Some("epoll"), Some(Backend::IoUring), NEW),
        Ok(Choice { backend: Backend::IoUring, reason: "the program asks for it".into() })
    );
    let err = choose(Some("uring"), None, NEW).expect_err("unknown");
    assert_eq!(err, BackendError::Unknown("uring".into()));
    assert_eq!(err.to_string(), "RT_REACTOR is `uring`: use io_uring, epoll or linux-aio");
}
