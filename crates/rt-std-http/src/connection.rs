//! One connection of the server (014 FR-002, 033 FR-003, FR-004): one task reads its requests, runs them and writes their
//! answers, all at the same time.

use std::cell::{Cell, RefCell};
use std::future::{Future, poll_fn};
use std::net::IpAddr;
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use rt_http_proto::http1::Request;
use rt_http_proto::server::{Conn, Incoming, Response};
use rt_runtime::{Alarm, Reader, Stopper, TcpStream, Writer, spawn};

use crate::fetch_bridge::{Options, answer};

/// The requests of a connection that run at once: with more, it reads no more.
const RUNNING: usize = 100;
/// The most bytes that go to the socket at once, whose client has the idle time to take them.
const PIECE: usize = 64 << 10;
/// The status of the answer when the program does not give one in time.
const GATEWAY_TIMEOUT: u16 = 504;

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
type Answering = Pin<Box<dyn Future<Output = (Response, String)>>>;

/// A request that runs.
struct Asked {
    /// Its name in the protocol.
    id: u32,
    /// When its program is late (`limits.request_timeout`).
    late_ms: u64,
    answer: Answering,
}

struct Connection {
    shared: Rc<Shared>,
    /// The address of its other side.
    peer: IpAddr,
    protocol: RefCell<Conn>,
    answers: RefCell<Vec<Asked>>,
    /// The requests that run, also those whose client has gone.
    running: Rc<Cell<usize>>,
    /// Since when a piece waits for the socket.
    writing_since_ms: Cell<Option<u64>>,
    /// The client sends no more.
    has_all: Cell<bool>,
    /// The connection ends.
    is_over: Cell<bool>,
    /// Something changed, so what waited may go on.
    has_moved: Cell<bool>,
}

/// One of the requests that run.
struct Running(Rc<Cell<usize>>);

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
pub(crate) async fn serve(mut stream: TcpStream, peer: IpAddr, shared: Rc<Shared>) {
    let (kind, settings) = (shared.options.protocol, shared.options.limits.connections);
    let connection = Connection {
        protocol: RefCell::new(Conn::new(kind, settings, shared.now_ms())),
        shared,
        peer,
        answers: RefCell::default(),
        running: Rc::default(),
        writing_since_ms: Cell::new(None),
        has_all: Cell::new(false),
        is_over: Cell::new(false),
        has_moved: Cell::new(false),
    };
    connection.run(&mut stream).await;
    let rest = connection.answers.take();
    if !rest.is_empty() {
        // Their programs go on, and nobody gets the answers.
        spawn(async move {
            for asked in rest {
                asked.answer.await;
            }
        });
    }
    let _ = stream.close().await;
}

impl Shared {
    fn now_ms(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

impl Connection {
    async fn run(&self, stream: &mut TcpStream) {
        let (reader, writer, stopper) = stream.split();
        let (mut reading, mut writing) = (pin!(self.read_all(reader)), pin!(self.write_all(writer)));
        let mut alarm = (Alarm::default(), u64::MAX);
        let mut has_read = false;
        poll_fn(|context| {
            loop {
                self.has_moved.set(false);
                has_read = has_read || reading.as_mut().poll(context).is_ready();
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
        if !has_read {
            // The engine keeps the read that waits, so it ends before its connection does.
            stopper.stop_reading();
            reading.await;
        }
    }

    /// The first value that `ready` gives. What it looks at changes only in this task, which asks again after each
    /// change.
    async fn when<T>(&self, mut ready: impl FnMut() -> Option<T>) -> T {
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
                Incoming::Request { id, request } => {
                    let late_ms = self.shared.now_ms().saturating_add(self.shared.options.limits.request_ms);
                    self.answers.borrow_mut().push(Asked { id, late_ms, answer: self.answering(request) });
                }
                Incoming::Cancelled { id } => self.leave(id),
            }
        }
    }

    fn answering(&self, request: Request) -> Answering {
        let (shared, peer, running) = (Rc::clone(&self.shared), self.peer, Running::new(&self.running));
        Box::pin(async move {
            let _running = running;
            answer(request, peer, &shared).await
        })
    }

    /// Lets the request `id` go on alone, for its client does not want the answer or has another.
    fn leave(&self, id: u32) {
        let mut answers = self.answers.borrow_mut();
        if let Some(at) = answers.iter().position(|asked| asked.id == id) {
            let Asked { answer, .. } = answers.swap_remove(at);
            spawn(async move {
                answer.await;
            });
        }
    }

    /// Lets the programs go on, and gives the protocol the answers that they made.
    fn poll_answers(&self, context: &mut Context<'_>) {
        let mut answers = self.answers.take();
        let mut has_answered = false;
        answers.retain_mut(|Asked { id, answer, .. }| {
            let Poll::Ready((response, reason)) = answer.as_mut().poll(context) else { return true };
            self.protocol.borrow_mut().respond_with_reason(*id, &response, &reason);
            has_answered = true;
            false
        });
        self.answers.borrow_mut().append(&mut answers);
        if has_answered {
            // The requests over the limit of HTTP/1.1 waited inside.
            self.take(&[]);
        }
    }

    /// Writes what there is until the connection ends.
    async fn write_all(&self, mut writer: Writer<'_>) {
        loop {
            let output = self.when(|| {
                let output = self.protocol.borrow_mut().take_output();
                let is_done =
                    self.protocol.borrow().is_closed() || self.has_all.get() && self.answers.borrow().is_empty();
                (is_done || !output.is_empty()).then_some(output)
            });
            let output = output.await;
            if output.is_empty() {
                return;
            }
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
        let is_late = |asked: &Asked| (asked.late_ms <= now).then_some(asked.id);
        let late: Vec<u32> = self.answers.borrow().iter().filter_map(is_late).collect();
        for &id in &late {
            let mut answer = Response::problem(GATEWAY_TIMEOUT);
            self.shared.options.security.protect(&mut answer, false, None);
            self.protocol.borrow_mut().respond(id, &answer);
            self.leave(id);
        }
        if !late.is_empty() {
            self.take(&[]);
        }
    }

    /// When the client is late with what it reads or sends, or the program with an answer.
    fn deadline_ms(&self) -> u64 {
        let idle_ms = self.shared.options.limits.connections.timeouts.idle_ms;
        let writing = self.writing_since_ms.get().map_or(u64::MAX, |since| since.saturating_add(idle_ms));
        let answers = self.answers.borrow().iter().map(|asked| asked.late_ms).min().unwrap_or(u64::MAX);
        self.protocol.borrow().deadline_ms().min(writing).min(answers)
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
