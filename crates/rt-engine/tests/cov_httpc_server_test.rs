//! Tests of the HTTP server over real TCP connections: the control object that runs a
//! server on every shard and listens with options, without and with TLS; a single server
//! with its TLS credentials set beforehand; listen errors with and without TLS; a request
//! that cannot be parsed, a content length with a sign, a streamed body the handler does not
//! read, and a reply whose body writer fails.
//!
//! Plain requests come from plain threads with blocking sockets; TLS requests come from the
//! engine's HTTP client. The reactor runs two shards (set before `main`).
#![cfg(target_os = "linux")]
#![allow(unsafe_code)]

rt_engine::use_engine_allocator!();
// Without the tls feature only the plain-HTTP case is built; the helpers it shares with the
// TLS cases stay.

use std::io::Read as _;
use std::io::Write as _;
use std::net::TcpStream;
use std::pin::Pin;
use std::rc::Rc;
use std::thread::JoinHandle;
use std::time::Duration;

use rt_engine::engine::core::future::{
    ExceptionPtr, Future, RuntimeError, make_exception_future, make_ready_future,
};
use rt_engine::engine::core::iostream::OutputStream;
use rt_engine::engine::core::sharded::this_shard_id;
use rt_engine::engine::core::sleep::sleep_steady as sleep;
use rt_engine::engine::core::sstring::Sstring;
use rt_engine::engine::core::thread::async_;
use rt_engine::engine::http::common::httpd::OperationType;
use rt_engine::engine::http::function_handlers::FunctionHandler;
use rt_engine::engine::http::httpd::httpd::HttpServer;
use rt_engine::engine::http::reply::Reply;
use rt_engine::engine::http::request::Request;
use rt_engine::engine::net::api::{ListenOptions, make_ipv4_address_ip_port};
use rt_engine::engine::testing::test_runner::testing::global_test_runner;
use rt_engine::engine::util::short_streams::util::read_entire_stream_contiguous;

/// Starts the test reactor with two shards before `main`.
#[used]
#[unsafe(link_section = ".init_array")]
static START_WITH_TWO_SHARDS: extern "C" fn() = {
    extern "C" fn start() {
        let args = ["cov_httpc_server_test".to_string(), "--smp=2".to_string()];
        global_test_runner().start(&args);
    }
    start
};

const LOCALHOST: u32 = 0x7f00_0001;

fn ss(s: &str) -> Sstring {
    Sstring::from(s)
}

fn free_port() -> Result<u16, ExceptionPtr> {
    let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(ExceptionPtr::from)?;
    let p = l.local_addr().map_err(ExceptionPtr::from)?.port();
    Ok(p)
}

/// Polls `cond` every 10 ms for up to 5 s, from an engine thread.
fn wait_until(what: &str, mut cond: impl FnMut() -> bool) -> Result<(), ExceptionPtr> {
    for _ in 0..500 {
        if cond() {
            return Ok(());
        }
        sleep(Duration::from_millis(10)).get()?;
    }
    panic!("timed out waiting for {}", what);
}

type PeerResult<T> = Result<T, String>;

/// Sends `request` over a new connection to `port` and returns everything the server sends
/// until it closes the connection.
fn raw_exchange(port: u16, request: Vec<u8>) -> JoinHandle<PeerResult<String>> {
    std::thread::spawn(move || {
        let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
        s.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
        s.write_all(&request).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        s.read_to_end(&mut out).map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    })
}

/// Waits, from an engine thread, for the peer thread `h` and returns its result.
fn join<T>(h: JoinHandle<PeerResult<T>>) -> Result<T, ExceptionPtr> {
    for _ in 0..1000 {
        if h.is_finished() {
            break;
        }
        sleep(Duration::from_millis(10)).get()?;
    }
    assert!(h.is_finished(), "the raw client did not finish");
    match h.join() {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(e)) => panic!("raw client failed: {}", e),
        Err(_) => panic!("raw client panicked"),
    }
}

/// A server on this shard only, its listeners sending every connection here.
fn fixed_options() -> ListenOptions {
    let mut lo = ListenOptions { reuse_address: true, ..ListenOptions::default() };
    lo.set_fixed_cpu(this_shard_id());
    lo
}

fn server_mut(s: &mut Pin<Box<HttpServer>>) -> &mut HttpServer {
    // SAFETY: the server is never moved out of its pin.
    unsafe { s.as_mut().get_unchecked_mut() }
}

rt_engine::engine_test_case!(a_server_handles_bad_requests_unread_bodies_and_failing_writers, {
    async_(|| -> Result<(), ExceptionPtr> {
        let mut s = Box::pin(HttpServer::new(&ss("cov-errors")));
        s.as_mut().start();
        server_mut(&mut s).set_content_streaming(true);
        let routes = &mut server_mut(&mut s)._routes;
        // Echoes the request body, read from its stream.
        routes.put(
            OperationType::Post,
            "/echo",
            Box::new(FunctionHandler::from_future_handler_function(
                Rc::new(|mut req: Box<Request>, mut rep: Box<Reply>| -> Future<Box<Reply>> {
                    let stream = req.content_stream;
                    // SAFETY: the server keeps the content stream alive while the handler runs.
                    unsafe { read_entire_stream_contiguous(&mut *stream) }.then(
                        move |body: Sstring| {
                            rep._content = body;
                            req.content = Sstring::new();
                            make_ready_future(rep)
                        },
                    )
                }),
                &ss("txt"),
            )),
        )?;
        // Answers without reading the request body.
        routes.put(
            OperationType::Post,
            "/ignore",
            Box::new(FunctionHandler::from_handle_function(
                Box::new(|_req: &Request, _rep: &mut Reply| -> Result<Sstring, ExceptionPtr> {
                    Ok(ss("ignored"))
                }),
                &ss("txt"),
            )),
        )?;
        // A reply whose body writer fails.
        routes.put(
            OperationType::Get,
            "/broken",
            Box::new(FunctionHandler::from_future_handler_function(
                Rc::new(|_req: Box<Request>, mut rep: Box<Reply>| -> Future<Box<Reply>> {
                    rep.write_body_with("txt", |_out: &mut OutputStream<u8>| -> Future<()> {
                        make_exception_future(ExceptionPtr::new(RuntimeError(
                            "the body cannot be written".to_string(),
                        )))
                    });
                    make_ready_future(rep)
                }),
                &ss("txt"),
            )),
        )?;
        let port = free_port()?;
        s.as_mut()
            .listen_opts(make_ipv4_address_ip_port(LOCALHOST, port), fixed_options())
            .get()?;

        // A request line that cannot be parsed: the reply uses version 1.1.
        let reply = join(raw_exchange(port, b"GARBAGE\r\n\r\n".to_vec()))?;
        assert!(reply.starts_with("HTTP/1.1 400 Bad Request"), "{}", reply);

        // A content length written with a sign.
        let reply = join(raw_exchange(
            port,
            b"POST /echo HTTP/1.1\r\nHost: t\r\nConnection: close\r\nContent-Length: +5\r\n\r\nhello"
                .to_vec(),
        ))?;
        assert!(reply.starts_with("HTTP/1.1 200 OK"), "{}", reply);
        assert!(reply.ends_with("hello"), "{}", reply);

        // A body the handler leaves unread: the server closes the kept-alive connection.
        let reply = join(raw_exchange(
            port,
            b"POST /ignore HTTP/1.1\r\nHost: t\r\nContent-Length: 10\r\n\r\n0123456789".to_vec(),
        ))?;
        assert!(reply.starts_with("HTTP/1.1 200 OK"), "{}", reply);
        assert!(reply.ends_with("ignored"), "{}", reply);

        // A body writer that fails: the reply is cut and the connection closed.
        let errors = s.reply_errors();
        let reply = join(raw_exchange(port, b"GET /broken HTTP/1.1\r\nHost: t\r\n\r\n".to_vec()))?;
        assert!(reply.starts_with("HTTP/1.1 200 OK"), "{}", reply);
        assert!(reply.to_ascii_lowercase().contains("transfer-encoding: chunked"), "{}", reply);
        wait_until("the reply error to be counted", || s.reply_errors() > errors)?;
        wait_until("every connection to close", || s.current_connections() == 0)?;
        server_mut(&mut s).stop().get()?;
        Ok(())
    })
});
