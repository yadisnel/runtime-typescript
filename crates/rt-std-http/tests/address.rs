//! The address of the server and the variable `PORT` (014 FR-002).

use rt_std_http::address::{DEFAULT, choose};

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
