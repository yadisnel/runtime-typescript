//! Queries over TCP to servers that do not end them.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

use rt_std_net::dns::ask_by_tcp;

/// A server that does `act` with its only connection.
fn server(act: impl FnOnce(TcpStream) + Send + 'static) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a socket");
    let place = listener.local_addr().expect("its address");
    std::thread::spawn(move || act(listener.accept().expect("a connection").0));
    place
}

#[test]
fn a_slow_server_does_not_pass_the_limit() {
    let place = server(|mut stream| {
        while stream.write_all(&[1]).is_ok() {
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let start = Instant::now();
    let error = ask_by_tcp(place, b"query", Duration::from_millis(200)).expect_err("no answer");
    assert!(matches!(error.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock), "{error}");
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_connection_that_ends_early_is_an_error() {
    let place = server(|mut stream| {
        let mut query = [0; 7];
        stream.read_exact(&mut query).expect("the query");
        assert_eq!(&query, b"\0\x05query");
        stream.write_all(b"\0\x09half").expect("written");
    });
    let error = ask_by_tcp(place, b"query", Duration::from_secs(5)).expect_err("no answer");
    assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
}
