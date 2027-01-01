//! The address of the server and the variable `PORT`.

use std::io::ErrorKind;

use rt_std_http::address::{DEFAULT, Taken, choose};

#[test]
fn the_variable_changes_the_port_and_not_the_host() {
    assert_eq!(choose(DEFAULT, None).map(|a| a.to_string()), Ok("0.0.0.0:3000".to_owned()));
    assert_eq!(choose(DEFAULT, Some("")), Ok(DEFAULT));
    assert_eq!(choose(DEFAULT, Some("8080")).map(|a| a.to_string()), Ok("0.0.0.0:8080".to_owned()));
    assert_eq!(choose(DEFAULT, Some("0")).map(|a| a.port()), Ok(0));
}

#[test]
fn what_is_not_a_port_is_an_error() {
    for text in ["65536", "+80", "-1", " 80", "http", "8080/tcp"] {
        let error = choose(DEFAULT, Some(text)).expect_err(text);
        assert_eq!(error.to_string(), format!("the variable PORT is '{text}', which is not a port from 0 to 65535"));
    }
}

#[test]
fn a_core_has_one_server_at_each_address() {
    let address = "127.0.0.1:8080".parse().expect("an address");
    let first = Taken::of(address).expect("a free address");
    let error = Taken::of(address).expect_err("another server has it");
    assert_eq!(error.kind(), ErrorKind::AddrInUse);
    drop(first);
    assert!(Taken::of(address).is_ok());
}

#[test]
fn the_port_that_the_system_chooses_is_for_all() {
    let address = "127.0.0.1:0".parse().expect("an address");
    let _first = Taken::of(address).expect("a free address");
    assert!(Taken::of(address).is_ok());
}

#[test]
fn a_server_has_the_port_that_the_system_chose_for_it() {
    let mut first = Taken::of("127.0.0.1:0".parse().expect("an address")).expect("a free address");
    let chosen = "127.0.0.1:41234".parse().expect("an address");
    first.is_at(chosen);
    assert_eq!(Taken::of(chosen).expect_err("the first one has it").kind(), ErrorKind::AddrInUse);
    drop(first);
    assert!(Taken::of(chosen).is_ok());
}

#[test]
fn a_server_of_all_the_interfaces_has_its_port_in_each_one() {
    let is_free = |taken: &str, asked: &str| {
        let _first = Taken::of(taken.parse().expect("an address")).expect("a free address");
        Taken::of(asked.parse().expect("an address")).is_ok()
    };
    for (all, one) in [("0.0.0.0:80", "127.0.0.1:80"), ("[::]:80", "127.0.0.1:80"), ("[::]:80", "[::1]:80")] {
        assert!(!is_free(all, one) && !is_free(one, all), "{all} and {one}");
    }
    for (one, other) in [("0.0.0.0:80", "127.0.0.1:81"), ("127.0.0.1:80", "127.0.0.2:80"), ("0.0.0.0:80", "[::1]:80")] {
        assert!(is_free(one, other), "{one} and {other}");
    }
}
