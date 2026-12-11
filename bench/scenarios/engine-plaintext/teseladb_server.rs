//! The plaintext server of `crates/rt-runtime/examples/plaintext.rs` written against the engine of `TeselaDB` at
//! `a89358192` (002 SC-003), with the API that engine has: every shard listens on the port of `RT_PLAINTEXT_PORT`
//! (8080 by default), the engine spreads the connections over the shards, and each request of a keep-alive connection,
//! pipelined ones included, gets `Hello, World!`. `cargo xtask engine-compare --stage-only` builds it next to the
//! staged engine as the crate `plaintext`.

use teseladb::engine::core::app_template::{AppTemplate, Config};
use teseladb::engine::core::coroutine::make_coroutine;
use teseladb::engine::core::future::{ExceptionPtr, Future};
use teseladb::engine::core::reactor::listen_with;
use teseladb::engine::core::smp::Smp;
use teseladb::engine::net::api::{ConnectedSocket, ConnectedSocketInputStreamConfig, ListenOptions};
use teseladb::engine::net::socket_defs::{Ipv4Addr, SocketAddress};

/// The answer to one request, the same bytes as the rt server's.
const RESPONSE: &[u8] = b"HTTP/1.1 200 OK\r\nServer: rt\r\nContent-Type: text/plain\r\nContent-Length: 13\r\n\
Date: Thu, 01 Jan 2026 00:00:00 GMT\r\n\r\nHello, World!";
const END_OF_HEAD: &[u8] = b"\r\n\r\n";
const DEFAULT_PORT: u16 = 8080;
/// The output buffer of a connection, the same as the rt server's streams.
const OUTPUT_BUFFER: usize = 8192;

/// Answers every complete request in `pending` and keeps the incomplete rest.
fn answer(pending: &mut Vec<u8>, out: &mut Vec<u8>) {
    let mut consumed = 0;
    while let Some(at) = pending[consumed..].windows(END_OF_HEAD.len()).position(|w| w == END_OF_HEAD) {
        consumed += at + END_OF_HEAD.len();
        out.extend_from_slice(RESPONSE);
    }
    pending.drain(..consumed);
}

async fn connection(mut socket: ConnectedSocket) -> Result<(), ExceptionPtr> {
    let mut input = socket.input(ConnectedSocketInputStreamConfig::default());
    let mut output = socket.output(OUTPUT_BUFFER);
    let mut pending = Vec::new();
    let mut out = Vec::new();
    loop {
        let chunk = input.read().await?;
        if chunk.as_slice().is_empty() {
            break;
        }
        pending.extend_from_slice(chunk.as_slice());
        answer(&mut pending, &mut out);
        if !out.is_empty() {
            output.write(&out).await?;
            output.flush().await?;
            out.clear();
        }
    }
    output.close().await
}

async fn serve(port: u16) -> Result<(), ExceptionPtr> {
    let address = SocketAddress::from_ipv4_addr(Ipv4Addr::from_string_port("0.0.0.0", port)?);
    let mut listener = listen_with(address, ListenOptions { reuse_address: true, ..Default::default() })?;
    loop {
        let accepted = listener.accept().await?;
        // The connection runs as a task of its own; its result is not needed.
        let _ = make_coroutine(connection(accepted.connection));
    }
}

fn main() {
    let port = std::env::var("RT_PLAINTEXT_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT);
    let mut app = AppTemplate::new(Config::default());
    let code = app.run(std::env::args().collect(), move || -> Future<()> {
        Smp::invoke_on_all(move || make_coroutine(serve(port)))
    });
    std::process::exit(code);
}
