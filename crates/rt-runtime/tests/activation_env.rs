//! Socket activation (002 FR-014): the variables `LISTEN_PID`, `LISTEN_FDS` and `LISTEN_FDNAMES` decide how many
//! descriptors from 3 on belong to this process and their listener names. Read without I/O, on any host;
//! `tests/socket_activation.rs` starts a real activated program on Linux.

use rt_runtime::activation::{ActivationError, names};

#[test]
fn descriptors_for_this_process_with_their_names() {
    assert_eq!(names(42, Some("42"), Some("2"), Some("http:admin")), Ok(vec!["http".to_owned(), "admin".to_owned()]));
    // Without LISTEN_FDNAMES each descriptor is named as systemd names it.
    assert_eq!(names(42, Some("42"), Some("2"), None), Ok(vec!["unknown".to_owned(), "unknown".to_owned()]));
}

#[test]
fn variables_of_another_process_or_none_activate_nothing() {
    assert_eq!(names(42, Some("41"), Some("2"), Some("a:b")), Ok(vec![]));
    assert_eq!(names(42, None, Some("2"), None), Ok(vec![]));
    assert_eq!(names(42, Some("42"), None, None), Ok(vec![]));
    assert_eq!(names(42, Some("42"), Some("0"), None), Ok(vec![]));
}

#[test]
fn malformed_variables_are_errors() {
    assert_eq!(names(42, Some("42"), Some("two"), None), Err(ActivationError::Count("two".into())));
    assert_eq!(names(42, Some("42"), Some("2"), Some("http")), Err(ActivationError::Names { count: 2, names: 1 }));
    assert_eq!(names(42, Some("x"), Some("1"), None), Ok(vec![]), "a LISTEN_PID that is not a number is not ours");
    assert_eq!(ActivationError::Count("two".into()).to_string(), "LISTEN_FDS is `two`: give a number of descriptors");
    assert_eq!(
        ActivationError::Names { count: 2, names: 1 }.to_string(),
        "LISTEN_FDNAMES names 1 descriptors and LISTEN_FDS counts 2"
    );
}
