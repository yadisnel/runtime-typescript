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
use rt_http_proto::server::{Conn, Incoming, Part, Response};
use rt_runtime::{Alarm, Reader, Stopper, TcpStream, Writer, spawn, spawn_blocking};

use crate::assets::FileBody;
use crate::dev::Answer;
use crate::dev_link;
use crate::drain::Entered;
use crate::fetch_bridge::{Answered, Options, answer};

/// The requests of a connection that run at once: with more, it reads no more.
const RUNNING: usize = 100;
/// The most bytes that go to the socket at once, whose client has the idle time to take them.
const PIECE: usize = 64 << 10;
/// The most bytes of a file that go to the socket at once, for the same reason.
const FILE_PIECE: u64 = 1 << 20;
/// The status of the answer when the program does not give one in time.
const GATEWAY_TIMEOUT: u16 = 504;
const BAD_REQUEST: u16 = 400;

/// How long a connection without requests waits for one that its client may be sending when the server ends.
const LINGER_MS: u64 = 1_000;

/// What the connections of a listener share.
#[derive(Debug)]
pub(crate) struct Shared {
    pub(crate) options: Options,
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
    /// When it came.
    since_ms: u64,
    /// The request for the program, once it has it.
    exchange: Rc<OnceCell<Rc<Exchange>>>,
    answer: Answering,
}

impl Asked {
    /// When the program is late: it gives its request a time, or `limits.request_timeout` does.
    fn late_ms(&self, usual_ms: u64) -> u64 {
        self.since_ms.saturating_add(self.exchange.get().and_then(|exchange| exchange.limit_ms()).unwrap_or(usual_ms))
    }

    /// Tells the program why nobody waits, and lets it go on alone.
    fn go_alone(self, left: Left) {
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
    /// When the request came.
    pub(crate) since_ms: u64,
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
    answers: RefCell<Vec<Asked>>,
    /// The files with the bodies that are being sent, by their requests.
    files: RefCell<HashMap<u32, FileBody>>,
    /// The requests that run, also those whose client has gone.
    running: Rc<Cell<usize>>,
    /// Since when a piece waits for the socket.
    writing_since_ms: Cell<Option<u64>>,
    /// The client sends no more.
    has_all: Cell<bool>,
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
    let connection = Connection {
        protocol: RefCell::new(Conn::new(kind, settings, shared.now_ms())),
        shared,
        peer,
        entered,
        ends_since_ms: Cell::new(None),
        answers: RefCell::default(),
        files: RefCell::default(),
        running: Rc::default(),
        writing_since_ms: Cell::new(None),
        has_all: Cell::new(false),
        is_over: Cell::new(false),
        has_moved: Cell::new(false),
    };
    connection.run(&mut stream).await;
    for asked in connection.answers.take() {
        asked.go_alone(Left::Client);
    }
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
        if protocol.is_switched() {
            protocol.close();
        } else {
            protocol.drain();
        }
    }

    /// Passes a WebSocket of the browser on to `rt dev`, once the connection is one (041).
    async fn link(&self) {
        let is_linked = self.when(|| {
            let is_linked = self.protocol.borrow().is_switched();
            (is_linked || self.is_over.get()).then_some(is_linked)
        });
        if !is_linked.await {
            return;
        }
        if let Some(dev) = &self.shared.options.dev {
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
                let has_room = self.running.get() < RUNNING && self.protocol.borrow().wants_read();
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
            self.take(&bytes);
        }
    }

    /// Starts the requests that `bytes` complete.
    fn take(&self, bytes: &[u8]) {
        let found = self.protocol.borrow_mut().feed(bytes, self.shared.now_ms());
        self.has_moved.set(true);
        self.start(found);
    }

    fn start(&self, found: Vec<Incoming>) {
        for incoming in found {
            match incoming {
                Incoming::Request { id, request } if self.answer_of_dev(id, &request) => {}
                Incoming::Request { id, request } => {
                    let asked = self.asked(id, request);
                    self.answers.borrow_mut().push(asked);
                }
                Incoming::Cancelled { id } => {
                    self.files.borrow_mut().remove(&id);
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

    fn asked(&self, id: u32, request: Request) -> Asked {
        let (exchange, since_ms) = (Rc::default(), self.shared.now_ms());
        let asking = Asking { running: Running::new(&self.running), since_ms, exchange: Rc::clone(&exchange) };
        let answer = Box::pin(answer(request, self.peer, Rc::clone(&self.shared), asking));
        Asked { id, since_ms, exchange, answer }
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
        let mut answers = self.answers.take();
        let mut has_answered = false;
        answers.retain_mut(|Asked { id, answer, .. }| {
            let Poll::Ready(Answered { response, reason, file }) = answer.as_mut().poll(context) else { return true };
            let mut protocol = self.protocol.borrow_mut();
            if let Some(file) = file {
                protocol.respond_apart(*id, response.status, &response.headers, file.length);
                self.files.borrow_mut().insert(*id, file);
            } else {
                protocol.respond_with_reason(*id, &response, &reason);
            }
            has_answered = true;
            false
        });
        self.answers.borrow_mut().append(&mut answers);
        if self.has_all.get() {
            self.tell_gone();
        }
        if has_answered {
            // The requests over the limit of HTTP/1.1 waited inside.
            self.take(&[]);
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
        let output = protocol.take_output();
        if !output.is_empty() {
            return Some(Next::Bytes(output));
        }
        if let Some(part) = protocol.part() {
            return Some(Next::Part(part));
        }
        let is_done = protocol.is_closed() || self.has_all.get() && self.answers.borrow().is_empty();
        is_done.then_some(Next::End)
    }

    /// Sends a part of a file. One that cannot be read ends its answer, and an error is of the socket.
    async fn send(&self, part: Part, writer: &mut Writer<'_>) -> io::Result<()> {
        let Part { id, offset, length, is_raw } = part;
        let file = self.files.borrow().get(&id).cloned();
        let Some(FileBody { file, first, length: whole }) = file else {
            self.protocol.borrow_mut().cut(id);
            return Ok(());
        };
        let sent = if is_raw {
            let sent = writer.send_file(&file, first + offset, length.min(FILE_PIECE)).await?;
            self.protocol.borrow_mut().written(id, sent);
            sent
        } else {
            let read = spawn_blocking(move || {
                let mut bytes = vec![0; usize::try_from(length).unwrap_or(0)];
                file.read_exact_at(&mut bytes, first + offset).map(|()| bytes)
            });
            let bytes = read.await.ok().and_then(Result::ok).unwrap_or_default();
            self.protocol.borrow_mut().give(id, &bytes);
            length.min(bytes.len() as u64)
        };
        if sent == 0 {
            eprintln!("error: a file was shorter than when the program was built");
            self.protocol.borrow_mut().cut(id);
        }
        if sent == 0 || offset + sent == whole {
            self.files.borrow_mut().remove(&id);
        }
        Ok(())
    }

    /// Writes what there is until the connection ends.
    async fn write_all(&self, mut writer: Writer<'_>) {
        loop {
            let output = match self.when(|| self.next()).await {
                Next::End => return,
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
        }
    }

    /// Answers the requests whose program is late, which goes on alone.
    fn answer_late(&self, now: u64) {
        let usual = self.shared.options.limits.request_ms;
        let is_late = |asked: &Asked| (asked.late_ms(usual) <= now).then_some(asked.id);
        let late: Vec<u32> = self.answers.borrow().iter().filter_map(is_late).collect();
        for &id in &late {
            let mut answer = Response::problem(GATEWAY_TIMEOUT);
            self.shared.options.security.protect(&mut answer, false, None);
            self.protocol.borrow_mut().respond(id, &answer);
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
        let mut protocol = self.protocol.borrow_mut();
        if !self.answers.borrow().is_empty() {
            // The client waits for the program.
            protocol.touch(now);
        }
        let cancelled = protocol.expire(now);
        drop(protocol);
        self.start(cancelled);
    }
}
