//! One connection of the server (014 FR-002, 033 FR-003, FR-004): one task reads its requests, runs them and writes their
//! answers, all at the same time.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::io;
use std::net::IpAddr;
use std::os::unix::fs::FileExt as _;
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use rt_abi::request_entry::{Exchange, Left};
use rt_http_proto::http1::Request;
use rt_http_proto::http2::Protocol;
use rt_http_proto::server::{Conn, Incoming, Part, Response};
use rt_runtime::{Alarm, Reader, Stopper, TcpStream, Writer, spawn, spawn_blocking};

use crate::accepted::Accepted;
use crate::accepted_link;
use crate::assets::FileBody;
use crate::dev::Answer;
use crate::dev_link;
use crate::drain::Entered;
use crate::fetch_bridge::{Answered, Apart, Options, answer};
use crate::record::Record;
use crate::request_log::RequestLog;
use crate::secure::{Agreed, Secure};
use crate::sending::{Sending, Taken};
use crate::traffic::{Kind, Open};
use crate::upload::{Arrived, BAD_REQUEST, Upload};

/// The requests of a connection that run at once: with more, it reads no more.
const RUNNING: usize = 100;
/// The most bytes that go to the socket at once, whose client has the idle time to take them.
const PIECE: usize = 64 << 10;
/// The most bytes of a file that go to the socket at once, for the same reason.
const FILE_PIECE: u64 = 1 << 20;
/// How long the server reads what a client still sends to a connection that it has closed.
const DRAIN: Duration = Duration::from_secs(2);
/// The status of the answer when the program does not give one in time.
const GATEWAY_TIMEOUT: u16 = 504;
/// The status of the answer when the client is late with a body that the program takes.
const REQUEST_TIMEOUT: u16 = 408;
/// When a request came whose body is still coming: its time does not count.
const ARRIVING: u64 = u64::MAX;
/// How long a connection without requests waits for one that its client may be sending when the server ends.
const LINGER_MS: u64 = 1_000;

/// What the connections of a listener share.
#[derive(Debug)]
pub(crate) struct Shared {
    pub(crate) options: Options,
    /// The lines of the log, as the project and the program want them.
    pub(crate) log: RefCell<RequestLog>,
    /// The host of a request without one.
    pub(crate) host: Rc<str>,
    /// What the times of the connections count from.
    pub(crate) start: Instant,
}

/// What makes an answer: it owns all it needs, so that it goes on when its client has left.
type Answering = Pin<Box<dyn Future<Output = Answered>>>;

/// A request that runs.
struct Asked {
    /// Its name in the protocol.
    id: u32,
    /// When it came, with the whole body.
    since_ms: Rc<Cell<u64>>,
    /// The request for the program, once it has it.
    exchange: Rc<OnceCell<Rc<Exchange>>>,
    record: Record,
    answer: Answering,
}

impl Asked {
    /// When the program is late: it gives its request a time, or `limits.request_timeout` does.
    fn late_ms(&self, usual_ms: u64) -> u64 {
        self.since_ms
            .get()
            .saturating_add(self.exchange.get().and_then(|exchange| exchange.limit_ms()).unwrap_or(usual_ms))
    }

    /// Tells the program why nobody waits, and lets it go on alone.
    fn go_alone(mut self, left: Left) {
        self.record.end();
        if let Some(exchange) = self.exchange.get() {
            exchange.leave(left);
        }
        spawn(async move {
            self.answer.await;
        });
    }
}

/// What the answer to a request takes with it.
pub(crate) struct Asking {
    pub(crate) running: Running,
    /// When the request came, with the whole body.
    pub(crate) since_ms: Rc<Cell<u64>>,
    /// The body, when it passes its limit.
    pub(crate) upload: Option<Rc<Upload>>,
    /// Whether the connection has TLS.
    pub(crate) is_tls: bool,
    /// Where the connection finds the request for the program.
    pub(crate) exchange: Rc<OnceCell<Rc<Exchange>>>,
}

/// What goes to the socket.
enum Next {
    /// What the protocol wrote.
    Bytes(Vec<u8>),
    /// A part of a file.
    Part(Part),
    /// Nothing more.
    End,
}

pub(crate) struct Connection {
    shared: Rc<Shared>,
    /// The address of its other side.
    peer: IpAddr,
    entered: Entered,
    /// When the server told it to finish.
    ends_since_ms: Cell<Option<u64>>,
    pub(crate) protocol: RefCell<Conn>,
    /// The TLS under the protocol.
    tls: Option<RefCell<Secure>>,
    /// Whether TLS lets nothing more through: it failed, or it was only for a proof.
    is_cut: Cell<bool>,
    /// Its place in the metrics, since its protocol is known.
    open: OnceCell<Open>,
    answers: RefCell<Vec<Asked>>,
    /// The files with the bodies that are being sent, by their requests.
    files: RefCell<HashMap<u32, (FileBody, Record)>>,
    /// The bodies that the programs give in chunks, by their requests.
    streams: RefCell<HashMap<u32, (Rc<Sending>, Record)>>,
    /// The WebSocket of the program that the connection has become.
    socket: OnceCell<Rc<Accepted>>,
    /// Whether the program of the WebSocket has as many messages as it may.
    is_full: Cell<bool>,
    /// The bodies that pass their limit and have not come, by their requests.
    uploads: RefCell<HashMap<u32, Rc<Upload>>>,
    /// The requests that run, also those whose client has gone.
    running: Rc<Cell<usize>>,
    /// Since when a piece waits for the socket.
    writing_since_ms: Cell<Option<u64>>,
    /// The client sends no more.
    has_all: Cell<bool>,
    /// The server has closed its side, and what the client still sends is for nobody.
    is_draining: Cell<bool>,
    /// The connection ends.
    pub(crate) is_over: Cell<bool>,
    /// Something changed, so what waited may go on.
    pub(crate) has_moved: Cell<bool>,
}

/// One of the requests that run, until the program has nothing more to do for it.
pub(crate) struct Running(Rc<Cell<usize>>);

impl Running {
    fn new(count: &Rc<Cell<usize>>) -> Self {
        count.set(count.get() + 1);
        Self(Rc::clone(count))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

/// Serves a connection until one of the sides ends it. An error of the socket ends it: there is nobody to tell.
pub(crate) async fn serve(mut stream: TcpStream, (peer, entered): (IpAddr, Entered), shared: Rc<Shared>) {
    let (kind, settings) = (shared.options.protocol, shared.options.limits.connections);
    let tls = shared.options.https.map(|https| Secure::new(https.site.config())).transpose();
    let Ok(tls) = tls else {
        eprintln!("error: a connection has no TLS: the system gave no random bytes");
        let _ = stream.close().await;
        return;
    };
    let connection = Connection {
        protocol: RefCell::new(Conn::new(kind, settings, shared.now_ms())),
        tls: tls.map(RefCell::new),
        is_cut: Cell::new(false),
        shared,
        peer,
        open: OnceCell::new(),
        entered,
        ends_since_ms: Cell::new(None),
        answers: RefCell::default(),
        files: RefCell::default(),
        streams: RefCell::default(),
        socket: OnceCell::new(),
        is_full: Cell::new(false),
        uploads: RefCell::default(),
        running: Rc::default(),
        writing_since_ms: Cell::new(None),
        has_all: Cell::new(false),
        is_draining: Cell::new(false),
        is_over: Cell::new(false),
        has_moved: Cell::new(false),
    };
    connection.run(&mut stream).await;
    let _ = stream.close().await;
    drop(connection);
}

impl Shared {
    pub(crate) fn now_ms(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

impl Connection {
    async fn run(&self, stream: &mut TcpStream) {
        let (reader, writer, stopper) = stream.split();
        let (mut reading, mut writing) = (pin!(self.read_all(reader)), pin!(self.write_all(writer)));
        let (mut linking, mut has_linked) = (pin!(self.link()), false);
        let mut alarm = (Alarm::default(), u64::MAX);
        let mut has_read = false;
        poll_fn(|context| {
            loop {
                self.has_moved.set(false);
                self.poll_end(context);
                has_read = has_read || reading.as_mut().poll(context).is_ready();
                has_linked = has_linked || linking.as_mut().poll(context).is_ready();
                self.poll_answers(context);
                self.poll_uploads(context);
                self.poll_streams(context);
                if writing.as_mut().poll(context).is_ready() {
                    return Poll::Ready(());
                }
                self.poll_time(context, &mut alarm, &stopper);
                if !self.has_moved.get() {
                    return Poll::Pending;
                }
            }
        })
        .await;
        self.leave_all();
        if !has_read && self.protocol.borrow().is_closed() {
            // Closing with bytes that nobody has read resets the connection, and the client would lose the answer
            // (RFC 9112, section 9.6).
            self.is_draining.set(true);
            stopper.stop_writing();
            let mut alarm = Alarm::default();
            alarm.set(DRAIN);
            poll_fn(|context| {
                has_read = reading.as_mut().poll(context).is_ready();
                if has_read { Poll::Ready(()) } else { alarm.poll_rung(context) }
            })
            .await;
        }
        self.is_over.set(true);
        if !has_linked {
            linking.await;
        }
        if !has_read {
            // The engine keeps the read that waits, so it ends before its connection does.
            stopper.stop_reading();
            reading.await;
        }
    }

    /// Finishes when the server ends.
    fn poll_end(&self, context: &Context<'_>) {
        if self.ends_since_ms.get().is_some() || !self.entered.has_to_finish(context.waker()) {
            return;
        }
        self.ends_since_ms.set(Some(self.shared.now_ms()));
        let mut protocol = self.protocol.borrow_mut();
        if !protocol.is_switched() {
            protocol.drain();
        } else if self.socket.get().is_none() {
            protocol.close();
        }
    }

    pub(crate) fn now_ms(&self) -> u64 {
        self.shared.now_ms()
    }

    /// Whether the server ends.
    pub(crate) fn is_ending(&self) -> bool {
        self.ends_since_ms.get().is_some()
    }

    /// Whether the client sends no more, or the connection is over.
    pub(crate) fn has_client_gone(&self) -> bool {
        self.has_all.get() || self.is_over.get()
    }

    /// Whether some bytes wait for the socket.
    pub(crate) fn is_writing(&self) -> bool {
        self.writing_since_ms.get().is_some()
    }

    /// Says whether the connection reads.
    pub(crate) fn set_reading(&self, reads: bool) {
        if self.is_full.replace(!reads) == reads {
            self.has_moved.set(true);
        }
    }

    /// Passes a WebSocket on to the program, or that of a page to `rt dev` (041), once the connection is one.
    async fn link(&self) {
        let is_linked = self.when(|| {
            let is_linked = self.protocol.borrow().is_switched();
            (is_linked || self.is_over.get()).then_some(is_linked)
        });
        if !is_linked.await {
            return;
        }
        if let Some(accepted) = self.socket.get() {
            accepted_link::speak(self, accepted).await;
        } else if let Some(dev) = &self.shared.options.dev {
            dev_link::pass(self, &dev.socket).await;
        }
        self.protocol.borrow_mut().close();
        self.has_moved.set(true);
    }

    /// The first value that `ready` gives. What it looks at changes only in this task, which asks again after each
    /// change.
    pub(crate) async fn when<T>(&self, mut ready: impl FnMut() -> Option<T>) -> T {
        poll_fn(|_| ready().map_or(Poll::Pending, Poll::Ready)).await
    }

    async fn read_all(&self, mut reader: Reader<'_>) {
        loop {
            let can_read = self.when(|| {
                let has_room = self.is_draining.get()
                    || self.running.get() < RUNNING && !self.is_full.get() && self.protocol.borrow().wants_read();
                self.is_over.get().then_some(false).or(has_room.then_some(true))
            });
            if !can_read.await {
                return;
            }
            let bytes = reader.read().await.unwrap_or_default();
            if self.is_over.get() {
                return;
            }
            if bytes.is_empty() {
                self.has_all.set(true);
                self.has_moved.set(true);
                return;
            }
            if self.is_draining.get() {
                continue;
            }
            if let Some(tls) = &self.tls {
                if self.open(&mut tls.borrow_mut(), &bytes) {
                    return;
                }
            } else {
                self.take(&bytes);
            }
        }
    }

    /// Starts the requests that the bytes of the socket complete once they are open; whether the client sends no more.
    fn open(&self, tls: &mut Secure, sealed: &[u8]) -> bool {
        let opened = tls.receive(sealed);
        self.has_moved.set(true);
        match opened.agreed {
            Some(Agreed::Http(protocol)) => {
                let settings = self.shared.options.limits.connections;
                self.protocol.replace(Conn::new(Some(protocol), settings, self.shared.now_ms()));
            }
            Some(Agreed::Proof) => self.is_cut.set(true),
            None => {}
        }
        if !opened.bytes.is_empty() {
            self.take(&opened.bytes);
        }
        if tls.is_spent() && !self.protocol.borrow().is_switched() {
            self.protocol.borrow_mut().drain();
        }
        if opened.is_over {
            self.has_all.set(true);
        }
        opened.is_over
    }

    /// Starts the requests that `bytes` complete.
    fn take(&self, bytes: &[u8]) {
        let found = self.protocol.borrow_mut().feed(bytes, self.shared.now_ms());
        if let Some(protocol) = self.protocol.borrow().protocol() {
            self.open.get_or_init(|| Open::new(if protocol == Protocol::Http2 { Kind::Http2 } else { Kind::Http1 }));
        }
        self.has_moved.set(true);
        self.start(found);
    }

    fn start(&self, found: Vec<Incoming>) {
        for incoming in found {
            match incoming {
                Incoming::Request { id, request } if self.answer_of_dev(id, &request) => {}
                Incoming::Request { id, request } => {
                    let asked = self.asked(id, request, None);
                    self.answers.borrow_mut().push(asked);
                }
                Incoming::Large { id, request } => {
                    let upload = Rc::new(Upload::default());
                    self.uploads.borrow_mut().insert(id, Rc::clone(&upload));
                    let asked = self.asked(id, request, Some(upload));
                    self.answers.borrow_mut().push(asked);
                }
                Incoming::Body { id, body } => self.end_upload(id, body),
                Incoming::Cancelled { id } => {
                    self.end_upload(id, Err(BAD_REQUEST));
                    self.end_file(id);
                    let stream = self.streams.borrow_mut().remove(&id);
                    if let Some((sending, mut record)) = stream {
                        record.end();
                        sending.leave();
                    }
                    self.leave(id, Left::Client);
                }
            }
        }
    }

    /// Answers a request that is for `rt dev`; whether it was.
    fn answer_of_dev(&self, id: u32, request: &Request) -> bool {
        let Some(answer) = self.shared.options.dev.as_ref().and_then(|dev| dev.answer(request, self.peer)) else {
            return false;
        };
        let mut protocol = self.protocol.borrow_mut();
        match answer {
            Answer::Whole(answer) => protocol.respond(id, &answer),
            Answer::Socket(fields) => {
                if !protocol.switch(id, &fields) {
                    protocol.respond(id, &Response::problem(BAD_REQUEST));
                }
            }
        }
        true
    }

    fn asked(&self, id: u32, request: Request, upload: Option<Rc<Upload>>) -> Asked {
        let (exchange, since_ms) = (Rc::default(), Rc::new(Cell::new(self.shared.now_ms())));
        let running = Running::new(&self.running);
        let is_stream = self.protocol.borrow().protocol() == Some(Protocol::Http2);
        let record = Record::new(&request, &self.shared, &exchange, is_stream.then(|| Open::new(Kind::Stream)));
        let (since, place) = (Rc::clone(&since_ms), Rc::clone(&exchange));
        let asking = Asking { running, since_ms: since, upload, is_tls: self.tls.is_some(), exchange: place };
        let answer = Box::pin(answer(request, self.peer, Rc::clone(&self.shared), asking));
        Asked { id, since_ms, exchange, record, answer }
    }

    /// Says from when the time of the request `id` counts.
    fn count_from(&self, id: u32, since_ms: u64) {
        if let Some(asked) = self.answers.borrow().iter().find(|asked| asked.id == id) {
            asked.since_ms.set(since_ms);
        }
    }

    /// Gives the program the body of the request `id`, when it waits for one.
    fn end_upload(&self, id: u32, body: Arrived) {
        let upload = self.uploads.borrow_mut().remove(&id);
        if let Some(upload) = upload {
            self.count_from(id, self.shared.now_ms());
            upload.give(body);
            self.has_moved.set(true);
        }
    }

    /// Ends with `status` the bodies that have not come of the requests that `is_one` takes.
    fn refuse_uploads(&self, status: u16, is_one: impl Fn(u32) -> bool) {
        let ids: Vec<u32> = self.uploads.borrow().keys().copied().filter(|&id| is_one(id)).collect();
        for id in ids {
            self.end_upload(id, Err(status));
        }
    }

    /// Whether the body of the request `id` is coming.
    fn is_arriving(&self, id: u32) -> bool {
        self.answers.borrow().iter().any(|asked| asked.id == id && asked.since_ms.get() == ARRIVING)
    }

    /// Lets the bodies come that the programs take.
    fn poll_uploads(&self, context: &Context<'_>) {
        let is_allowed = |(&id, upload): (&u32, &Rc<Upload>)| match upload.poll_allowed(context) {
            Poll::Ready(max_body) => Some((id, max_body)),
            Poll::Pending => None,
        };
        let allowed: Vec<(u32, usize)> = self.uploads.borrow().iter().filter_map(is_allowed).collect();
        for (id, max_body) in allowed {
            self.count_from(id, ARRIVING);
            let found = self.protocol.borrow_mut().allow(id, max_body, self.shared.now_ms());
            self.has_moved.set(true);
            self.start(found);
        }
        if self.has_all.get() {
            self.refuse_uploads(BAD_REQUEST, |id| self.is_arriving(id));
        }
    }

    /// Tells the programs that their client has gone, and lets them go on alone.
    fn leave_all(&self) {
        self.refuse_uploads(BAD_REQUEST, |_| true);
        for asked in self.answers.take() {
            asked.go_alone(Left::Client);
        }
        self.leave_streams();
        for (_, (_, mut record)) in self.files.take() {
            record.end();
        }
    }

    /// Ends the body of the request `id`, when it is a file.
    fn end_file(&self, id: u32) {
        let file = self.files.borrow_mut().remove(&id);
        if let Some((_, mut record)) = file {
            record.end();
        }
    }

    /// Gives the protocol the answer to the request `id`.
    fn give(&self, id: u32, answered: Answered, mut record: Record) {
        let Answered { response, reason, apart } = answered;
        let mut protocol = self.protocol.borrow_mut();
        match apart {
            Some(Apart::File(file)) => {
                record.answer(response.status);
                if protocol.respond_apart(id, response.status, &response.headers, file.length) {
                    self.files.borrow_mut().insert(id, (file, record));
                } else {
                    record.end();
                }
            }
            Some(Apart::Stream(sending)) => {
                record.answer(response.status);
                protocol.start_stream(id, response.status, &response.headers);
                self.streams.borrow_mut().insert(id, (sending, record));
            }
            Some(Apart::Socket(accepted)) => {
                if protocol.switch(id, &response.headers) {
                    record.answer(response.status);
                    let _ = self.socket.set(accepted);
                } else {
                    let refused = Response::problem(BAD_REQUEST);
                    protocol.respond(id, &refused);
                    record.answer_whole(&refused);
                    accepted.lose();
                }
                self.has_moved.set(true);
                record.end();
            }
            None => {
                protocol.respond_with_reason(id, &response, &reason);
                record.answer_whole(&response);
                record.end();
            }
        }
    }

    /// Lets the request `id` go on alone, for its client does not want the answer or has another.
    fn leave(&self, id: u32, left: Left) {
        let mut answers = self.answers.borrow_mut();
        if let Some(at) = answers.iter().position(|asked| asked.id == id) {
            answers.swap_remove(at).go_alone(left);
        }
    }

    /// Lets the programs go on, and gives the protocol the answers that they made.
    fn poll_answers(&self, context: &mut Context<'_>) {
        let mut answers = Vec::new();
        let mut answered = Vec::new();
        for mut asked in self.answers.take() {
            match asked.answer.as_mut().poll(context) {
                Poll::Pending => answers.push(asked),
                Poll::Ready(given) => {
                    self.give(asked.id, given, asked.record);
                    answered.push(asked.id);
                }
            }
        }
        self.answers.borrow_mut().append(&mut answers);
        if self.has_all.get() {
            self.tell_gone();
            self.leave_streams();
        }
        for &id in &answered {
            // Nobody reads a body that comes after the answer.
            self.end_upload(id, Err(BAD_REQUEST));
        }
        if !answered.is_empty() {
            // The requests over the limit of HTTP/1.1 waited inside.
            self.take(&[]);
        }
    }

    /// Gives the protocol the next chunks of the bodies whose client has taken those before.
    fn poll_streams(&self, context: &Context<'_>) {
        let mut streams = self.streams.take();
        let before = streams.len();
        streams.retain(|&id, (sending, record)| {
            let mut protocol = self.protocol.borrow_mut();
            match protocol.takes_more(id) {
                Some(true) => {}
                Some(false) => return true,
                None => {
                    protocol.end_stream(id);
                    record.end();
                    sending.refuse();
                    return false;
                }
            }
            match sending.poll_take(context) {
                Poll::Pending => return true,
                Poll::Ready(Taken::Chunk(chunk)) => {
                    protocol.stream(id, &chunk);
                    record.send(chunk.len() as u64);
                    self.has_moved.set(true);
                    return true;
                }
                Poll::Ready(Taken::End(true)) => protocol.end_stream(id),
                Poll::Ready(Taken::End(false)) => protocol.cut(id),
            }
            record.end();
            false
        });
        let has_ended = streams.len() < before;
        self.streams.replace(streams);
        if has_ended {
            // The requests over the limit of HTTP/1.1 waited inside.
            self.take(&[]);
        }
    }

    /// Ends the bodies in chunks, which nobody reads: a client that closes its side in the middle of one has gone.
    fn leave_streams(&self) {
        for (id, (sending, mut record)) in self.streams.take() {
            record.end();
            sending.leave();
            self.protocol.borrow_mut().cut(id);
        }
    }

    /// Tells the programs that their client has closed its side. It has left, as far as anybody can know, and one that
    /// still reads gets its answers.
    fn tell_gone(&self) {
        for asked in self.answers.borrow().iter() {
            if let Some(exchange) = asked.exchange.get() {
                exchange.leave(Left::Client);
            }
        }
    }

    /// What the client gets next, when there is something.
    fn next(&self) -> Option<Next> {
        let mut protocol = self.protocol.borrow_mut();
        let mut output = protocol.take_output();
        if let Some(tls) = &self.tls {
            output = self.seal(&mut tls.borrow_mut(), &output);
        }
        if !output.is_empty() {
            return Some(Next::Bytes(output));
        }
        if self.is_cut.get() {
            return Some(Next::End);
        }
        if let Some(part) = protocol.part() {
            return Some(Next::Part(part));
        }
        let is_done = protocol.is_closed() || self.has_all.get() && self.answers.borrow().is_empty();
        is_done.then_some(Next::End)
    }

    /// What goes to the socket for `data`, with what TLS says of its own.
    fn seal(&self, tls: &mut Secure, data: &[u8]) -> Vec<u8> {
        if !data.is_empty() && !tls.send(data) {
            self.is_cut.set(true);
        }
        tls.take_output()
    }

    /// Sends a part of a file. One that cannot be read ends its answer, and an error is of the socket.
    async fn send(&self, part: Part, writer: &mut Writer<'_>) -> io::Result<()> {
        let Part { id, offset, length, is_raw } = part;
        let file = self.files.borrow().get(&id).map(|(file, _)| file.clone());
        let Some(FileBody { file, first, length: whole }) = file else {
            self.protocol.borrow_mut().cut(id);
            return Ok(());
        };
        let sent = if is_raw && self.tls.is_none() {
            let sent = writer.send_file(&file, first + offset, length.min(FILE_PIECE)).await?;
            self.protocol.borrow_mut().written(id, sent);
            sent
        } else {
            // Only the kernel sends more than a piece without having it in memory.
            let length = if is_raw { length.min(PIECE as u64) } else { length };
            let read = spawn_blocking(move || {
                let mut bytes = vec![0; usize::try_from(length).unwrap_or(0)];
                file.read_exact_at(&mut bytes, first + offset).map(|()| bytes)
            });
            let bytes = read.await.ok().and_then(Result::ok).unwrap_or_default();
            let sent = length.min(bytes.len() as u64);
            match &self.tls {
                Some(tls) if is_raw => {
                    let sealed = self.seal(&mut tls.borrow_mut(), &bytes);
                    writer.write_all(&sealed).await?;
                    self.protocol.borrow_mut().written(id, sent);
                }
                _ => self.protocol.borrow_mut().give(id, &bytes),
            }
            sent
        };
        if sent == 0 {
            eprintln!("error: a file has fewer bytes than its answer said");
            self.protocol.borrow_mut().cut(id);
        }
        if let Some((_, record)) = self.files.borrow_mut().get_mut(&id) {
            record.send(sent);
        }
        if sent == 0 || offset + sent == whole {
            self.end_file(id);
        }
        Ok(())
    }

    /// Writes what there is until the connection ends.
    async fn write_all(&self, mut writer: Writer<'_>) {
        loop {
            let output = match self.when(|| self.next()).await {
                Next::End => {
                    if let Some(tls) = &self.tls {
                        tls.borrow_mut().close();
                        let last = tls.borrow_mut().take_output();
                        // The client may have left before.
                        let _ = writer.write_all(&last).await;
                    }
                    return;
                }
                Next::Bytes(output) => output,
                Next::Part(part) => {
                    self.writing_since_ms.set(Some(self.shared.now_ms()));
                    self.has_moved.set(true);
                    if self.send(part, &mut writer).await.is_err() {
                        return;
                    }
                    self.writing_since_ms.set(None);
                    self.has_moved.set(true);
                    self.protocol.borrow_mut().touch(self.shared.now_ms());
                    continue;
                }
            };
            for piece in output.chunks(PIECE) {
                self.writing_since_ms.set(Some(self.shared.now_ms()));
                self.has_moved.set(true);
                if writer.write_all(piece).await.is_err() {
                    return;
                }
                self.protocol.borrow_mut().touch(self.shared.now_ms());
            }
            self.writing_since_ms.set(None);
            // A body in chunks waited for this.
            self.has_moved.set(true);
        }
    }

    /// Answers the requests whose program is late, which goes on alone.
    fn answer_late(&self, now: u64) {
        let usual = self.shared.options.limits.request_ms;
        let is_late = |asked: &Asked| (asked.late_ms(usual) <= now).then_some(asked.id);
        let late: Vec<u32> = self.answers.borrow().iter().filter_map(is_late).collect();
        for &id in &late {
            let mut answer = Response::problem(GATEWAY_TIMEOUT);
            self.shared.options.security.protect(&mut answer, self.tls.is_some(), None);
            self.protocol.borrow_mut().respond(id, &answer);
            if let Some(asked) = self.answers.borrow_mut().iter_mut().find(|asked| asked.id == id) {
                asked.record.answer_whole(&answer);
            }
            self.end_upload(id, Err(BAD_REQUEST));
            self.leave(id, Left::Time);
        }
        if !late.is_empty() {
            self.take(&[]);
        }
    }

    /// When the client is late with what it reads or sends, or the program with an answer.
    fn deadline_ms(&self) -> u64 {
        let idle_ms = self.shared.options.limits.connections.timeouts.idle_ms;
        let writing = self.writing_since_ms.get().map_or(u64::MAX, |since| since.saturating_add(idle_ms));
        let usual = self.shared.options.limits.request_ms;
        let answers = self.answers.borrow().iter().map(|asked| asked.late_ms(usual)).min().unwrap_or(u64::MAX);
        let ends = self.idle_end_ms().unwrap_or(u64::MAX);
        self.protocol.borrow().deadline_ms().min(writing).min(answers).min(ends)
    }

    /// When a connection without requests ends, once the server does.
    fn idle_end_ms(&self) -> Option<u64> {
        let since = self.ends_since_ms.get()?;
        self.protocol.borrow().is_idle().then(|| since.saturating_add(LINGER_MS))
    }

    /// Whether the client waits for the program: for an answer, or for more of a body whose bytes it has taken.
    fn waits_for_program(&self) -> bool {
        let protocol = self.protocol.borrow();
        self.answers.borrow().iter().any(|asked| asked.since_ms.get() != ARRIVING)
            || self.streams.borrow().keys().any(|&id| protocol.takes_more(id) == Some(true))
    }

    /// Ends what the client is late with. The alarm goes with the time when it rings: a later deadline does not move it.
    fn poll_time(&self, context: &mut Context<'_>, (alarm, rings_ms): &mut (Alarm, u64), stopper: &Stopper) {
        let deadline = self.deadline_ms();
        if deadline < *rings_ms {
            alarm.set(Duration::from_millis(deadline.saturating_sub(self.shared.now_ms())));
            *rings_ms = deadline;
        }
        if alarm.poll_rung(context).is_pending() {
            return;
        }
        *rings_ms = u64::MAX;
        self.has_moved.set(true);
        let now = self.shared.now_ms();
        let idle_ms = self.shared.options.limits.connections.timeouts.idle_ms;
        if self.writing_since_ms.get().is_some_and(|since| since.saturating_add(idle_ms) <= now) {
            stopper.stop_writing();
            return;
        }
        self.answer_late(now);
        if self.idle_end_ms().is_some_and(|end| end <= now) {
            self.protocol.borrow_mut().close();
            return;
        }
        let waits = self.waits_for_program();
        if !waits && self.protocol.borrow().deadline_ms() <= now {
            self.refuse_uploads(REQUEST_TIMEOUT, |id| self.is_arriving(id));
        }
        let mut protocol = self.protocol.borrow_mut();
        if waits {
            protocol.touch(now);
        }
        let cancelled = protocol.expire(now);
        drop(protocol);
        self.start(cancelled);
    }
}
