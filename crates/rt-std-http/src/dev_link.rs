//! The connections of the program to the `rt dev` that started it (`contracts/api-rt-dev.md`): one that tells when it
//! has gone, and one for each WebSocket of the browser.

use std::future::{Future as _, poll_fn};
use std::io::{self, Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::pin::pin;
use std::task::Poll;

use rt_runtime::signals::begin_shutdown;
use rt_runtime::{Reader, Writer, connect_unix};

use crate::connection::Connection;
use crate::dev::{CONTROL_LINE, SOCKET_LINE};

/// Ends the program, as `SIGTERM` does, when the `rt dev` that answers at `socket` ends.
pub(crate) fn follow(socket: String) {
    let waits = move || {
        let ended = UnixStream::connect(&socket).and_then(|mut stream| {
            stream.write_all(CONTROL_LINE.as_bytes())?;
            stream.read(&mut [0])
        });
        if let Err(error) = ended {
            eprintln!("warning: the connection with `rt dev` failed: {error}");
        }
        begin_shutdown();
    };
    if let Err(error) = std::thread::Builder::new().name("rt-dev".to_owned()).spawn(waits) {
        eprintln!("warning: the program does not know when `rt dev` ends: {error}");
    }
}

/// Passes the bytes of the WebSocket of `page` to `rt dev`, which answers at `socket`, and those of `rt dev` to the page,
/// until one of them ends.
pub(crate) async fn pass(page: &Connection, socket: &str) {
    if let Err(error) = between(page, Path::new(socket)).await {
        rt_abi::console_entry::complain(&format!("warning: a page has no connection with `rt dev`: {error}"));
    }
}

async fn between(page: &Connection, socket: &Path) -> io::Result<()> {
    let mut stream = connect_unix(socket).await?;
    let written = stream.write_all(SOCKET_LINE.as_bytes()).await;
    if written.is_ok() {
        let (reader, writer, stopper) = stream.split();
        let (mut to_page, mut from_page) = (pin!(give(page, reader)), pin!(take(page, writer)));
        let has_ended = poll_fn(|context| {
            if to_page.as_mut().poll(context).is_ready() {
                return Poll::Ready(true);
            }
            from_page.as_mut().poll(context).map(|()| false)
        });
        if !has_ended.await {
            // The engine keeps the read that waits, so it ends before its connection does.
            stopper.stop_reading();
            to_page.await;
        }
    }
    let closed = stream.close().await;
    written.and(closed)
}

/// Gives the page what `rt dev` sends, until it ends.
async fn give(page: &Connection, mut reader: Reader<'_>) {
    loop {
        let bytes = reader.read().await.unwrap_or_default();
        if bytes.is_empty() {
            return;
        }
        page.protocol.borrow_mut().send(&bytes);
        page.has_moved.set(true);
    }
}

/// Gives `rt dev` what the page sends, until the page ends or `rt dev` takes no more.
async fn take(page: &Connection, mut writer: Writer<'_>) {
    loop {
        let bytes = page.when(|| {
            let bytes = page.protocol.borrow_mut().take_received();
            (page.is_over.get() || !bytes.is_empty()).then_some(bytes)
        });
        let bytes = bytes.await;
        if bytes.is_empty() || writer.write_all(&bytes).await.is_err() {
            return;
        }
    }
}
