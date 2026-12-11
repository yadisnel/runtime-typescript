//! A TCP echo server on the POSIX stack: it listens on `127.0.0.1` at the port of `ECHO_PORT`,
//! prints `listening` once it does, serves one connection by writing back every byte it reads
//! until the peer closes its side, then exits.

#![cfg(target_os = "linux")]

use rt_engine::engine::core::app_template::{AppTemplate, Config};
use rt_engine::engine::core::future::ExceptionPtr;
use rt_engine::engine::core::reactor::listen_with;
use rt_engine::engine::core::thread::async_;
use rt_engine::engine::net::api::{ConnectedSocketInputStreamConfig, ListenOptions};
use rt_engine::engine::net::socket_defs::{Ipv4Addr, SocketAddress};

/// Serves one connection; runs on an engine thread, so it may wait on futures.
fn serve(port: u16) -> Result<(), ExceptionPtr> {
    let address = SocketAddress::from_ipv4_addr(Ipv4Addr::from_string_port("127.0.0.1", port)?);
    let mut listener =
        listen_with(address, ListenOptions { reuse_address: true, ..Default::default() })?;
    println!("listening");
    let mut connection = listener.accept().get()?.connection;
    let mut input = connection.input(ConnectedSocketInputStreamConfig::default());
    let mut output = connection.output(8192);
    loop {
        let chunk = input.read().get()?;
        if chunk.as_slice().is_empty() {
            break;
        }
        output.write(chunk.as_slice()).get()?;
        output.flush().get()?;
    }
    output.close().get()?;
    input.close().get()
}

pub(crate) fn main() {
    let port = std::env::var("ECHO_PORT").ok().and_then(|p| p.parse::<u16>().ok());
    let Some(port) = port else {
        eprintln!("echo: set ECHO_PORT to the port to listen on");
        std::process::exit(2);
    };
    let mut app = AppTemplate::new(Config::default());
    let code = app.run(std::env::args().collect(), move || async_(move || serve(port)));
    std::process::exit(code);
}
