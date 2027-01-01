//! The requests of HTTP/2 (RFC 9113), all on one connection.
//!
//! No task of its own reads the connection. One of the requests that wait reads for all, and when it has what it wanted
//! another one goes on. The bytes that come while nobody waits are read by the next request.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rt_http_proto::http2_client::{Client, Event, Settings};
use rt_std_net::NetError;
use rt_std_net::link::{Link, detach};
use rt_std_net::wait::Waiters;

use super::upload::{Place, length_of};
use super::{Again, Content, Failure, Head, Kind, Request, broken};

/// The server did nothing with the request (RFC 9113, section 7).
const REFUSED_STREAM: u32 = 7;

/// What waits for each request.
#[derive(Default)]
struct Waiting {
    events: VecDeque<Event>,
}

/// A connection that the requests share.
pub(super) struct Shared {
    link: Link,
    client: RefCell<Client>,
    waiting: RefCell<BTreeMap<u32, Waiting>>,
    is_reading: Cell<bool>,
    /// Why the connection ended.
    ended: RefCell<Option<NetError>>,
    changes: Waiters,
    used: Cell<Instant>,
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shared").field("running", &self.client.borrow().running()).finish_non_exhaustive()
    }
}

/// The turn of the request that reads for all.
struct Reading<'a>(&'a Shared);

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        self.0.is_reading.set(false);
        self.0.changes.wake();
    }
}

/// What a request does next.
enum Step<'a> {
    Has(Event),
    Ended(NetError),
    Reads(Reading<'a>),
}

/// What a part of a body does next.
enum Sent<'a> {
    /// It has gone, or it never will; whether the server takes more.
    Gone(bool),
    Reads(Reading<'a>),
}

impl Shared {
    pub(super) fn new(link: Link) -> Rc<Self> {
        Rc::new(Self {
            link,
            client: RefCell::new(Client::new(Settings::default())),
            waiting: RefCell::default(),
            is_reading: Cell::default(),
            ended: RefCell::default(),
            changes: Waiters::default(),
            used: Cell::new(Instant::now()),
        })
    }

    /// Whether the connection takes requests.
    pub(super) fn is_open(&self) -> bool {
        self.ended.borrow().is_none() && self.client.borrow().is_open()
    }

    pub(super) fn is_idle(&self) -> bool {
        self.client.borrow().running() == 0
    }

    pub(super) fn is_idle_for(&self, time: Duration) -> bool {
        self.is_idle() && self.used.get().elapsed() >= time
    }

    /// Waits until the server takes one more request, or none.
    pub(super) async fn wait_for_room(&self) {
        self.changes.until(|| (!self.is_open() || self.client.borrow().has_room()).then_some(())).await;
    }

    pub(super) fn close(&self) {
        self.end(broken("the connection has ended"));
        let link = self.link.clone();
        detach(async move { link.close().await });
    }

    fn end(&self, error: NetError) {
        self.ended.borrow_mut().get_or_insert(error);
        self.changes.wake();
    }

    async fn flush(&self) -> Result<(), NetError> {
        let out = self.client.borrow_mut().take_output();
        if out.is_empty() {
            return Ok(());
        }
        let written = self.link.write(out).await;
        if let Err(error) = &written {
            self.end(error.clone());
        }
        written
    }

    /// Gives each request what came for it.
    fn deliver(&self, events: Vec<Event>) {
        let mut waiting = self.waiting.borrow_mut();
        for event in events {
            match &event {
                Event::Head { stream, .. }
                | Event::Data { stream, .. }
                | Event::End { stream }
                | Event::Reset { stream, .. } => {
                    if let Some(waiting) = waiting.get_mut(stream) {
                        waiting.events.push_back(event);
                    }
                }
                Event::GoAway { .. } => {}
                Event::Failed { code } => {
                    let error = broken(format!("the connection of HTTP/2 failed with the code {code}"));
                    self.ended.borrow_mut().get_or_insert(error);
                }
            }
        }
    }

    /// Reads once for all the requests.
    async fn read(&self) -> Result<(), NetError> {
        let read = self.link.read().await;
        self.take(read).await
    }

    /// Takes what came while no request waited: the server may have left, and then no request goes to it.
    pub(super) async fn catch_up(&self) {
        while self.is_open() && !self.is_reading.replace(true) {
            let _reading = Reading(self);
            let Some(read) = self.link.glance().await else { return };
            // The connection keeps its error.
            let _ = self.take(read).await;
        }
        if !self.is_open() && self.is_idle() {
            self.close();
        }
    }

    /// Gives each request what a read has for it.
    async fn take(&self, read: Result<Vec<u8>, NetError>) -> Result<(), NetError> {
        match read {
            Ok(data) if data.is_empty() => self.end(broken("the server closed the connection")),
            Err(error) => self.end(error),
            Ok(data) => {
                let events = self.client.borrow_mut().feed(&data);
                self.deliver(events);
                self.changes.wake();
                self.flush().await?;
            }
        }
        Ok(())
    }

    fn step(&self, stream: u32) -> Option<Step<'_>> {
        if let Some(event) = self.waiting.borrow_mut().get_mut(&stream).and_then(|waiting| waiting.events.pop_front()) {
            return Some(Step::Has(event));
        }
        if let Some(error) = self.ended.borrow().as_ref() {
            return Some(Step::Ended(error.clone()));
        }
        (!self.is_reading.replace(true)).then(|| Step::Reads(Reading(self)))
    }

    /// Sends bytes of the body of a request, the last ones when `is_last`, and waits until they have gone. Whether the
    /// server takes more.
    pub(super) async fn send_part(&self, stream: u32, part: &[u8], is_last: bool) -> bool {
        if !self.client.borrow().takes(stream) {
            return false;
        }
        self.client.borrow_mut().send(stream, part, is_last);
        if self.flush().await.is_err() {
            return false;
        }
        loop {
            match self.changes.until(|| self.step_of_part(stream)).await {
                Sent::Gone(takes_more) => return takes_more,
                Sent::Reads(_reading) => {
                    // The window of the server comes with what it says. The next step finds the end of the connection.
                    let _ = self.read().await;
                }
            }
        }
    }

    fn step_of_part(&self, stream: u32) -> Option<Sent<'_>> {
        let client = self.client.borrow();
        if self.ended.borrow().is_some() || client.pending(stream) == 0 {
            return Some(Sent::Gone(self.ended.borrow().is_none() && client.takes(stream)));
        }
        (!self.is_reading.replace(true)).then(|| Sent::Reads(Reading(self)))
    }

    /// Ends a request whose body will not be whole.
    pub(super) fn stop(self: &Rc<Self>, stream: u32) {
        self.client.borrow_mut().cancel(stream);
        self.changes.wake();
        let shared = Rc::clone(self);
        // The connection keeps its error for whoever uses it.
        detach(async move { drop(shared.flush().await) });
    }

    /// What came for a request, or why nothing will.
    async fn next(&self, stream: u32) -> Result<Event, NetError> {
        loop {
            match self.changes.until(|| self.step(stream)).await {
                Step::Has(event) => return Ok(event),
                Step::Ended(error) => return Err(error),
                Step::Reads(_reading) => {
                    // The error of a write says that the connection ended, which the next step finds.
                    let _ = self.read().await;
                }
            }
        }
    }
}

/// The body of an answer.
pub(super) struct Body {
    shared: Rc<Shared>,
    stream: u32,
    has_ended: bool,
}

impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Body").field("stream", &self.stream).finish_non_exhaustive()
    }
}

impl Drop for Body {
    fn drop(&mut self) {
        let shared = Rc::clone(&self.shared);
        shared.waiting.borrow_mut().remove(&self.stream);
        // Nothing happens when the answer had ended.
        shared.client.borrow_mut().cancel(self.stream);
        shared.used.set(Instant::now());
        shared.changes.wake();
        let is_last = !shared.is_open() && shared.is_idle();
        detach(async move {
            // The connection keeps its error for whoever uses it.
            let _ = shared.flush().await;
            if is_last {
                shared.link.close().await;
            }
        });
    }
}

fn reset(code: u32) -> Failure {
    let error = broken(format!("the server ended the request with the code {code}"));
    Failure { error, again: if code == REFUSED_STREAM { Again::Always } else { Again::Never } }
}

/// Sends a request and waits for the head of its answer.
pub(super) async fn send(shared: &Rc<Shared>, request: &Request) -> Result<(Head, Kind), Failure> {
    let authority = request.host_field();
    let place = (&*request.method, if request.is_tls { "https" } else { "http" }, &*authority, &*request.path);
    let mut headers = request.headers.clone();
    let given = length_of(&headers)?;
    let is_empty = match &request.body {
        Content::Whole(body) => {
            let has_length = !body.is_empty() || matches!(&*request.method, "POST" | "PUT" | "PATCH");
            if given.is_some_and(|given| given != body.len()) {
                return Err(broken("the length of the request is not that of its body").into());
            }
            if has_length && given.is_none() {
                headers.push(("content-length".to_owned(), body.len().to_string()));
            }
            body.is_empty()
        }
        Content::Parts(_) => false,
    };
    // The room may have gone between the wait for it and this.
    let gone = || Failure { error: broken("the connection takes no more requests"), again: Again::Always };
    let stream = shared.client.borrow_mut().request(place, &headers, is_empty).ok_or_else(gone)?;
    shared.waiting.borrow_mut().insert(stream, Waiting::default());
    let mut body = Body { shared: Rc::clone(shared), stream, has_ended: false };
    match &request.body {
        Content::Whole(body) if !is_empty => shared.client.borrow_mut().send(stream, body, true),
        Content::Whole(_) => {}
        Content::Parts(upload) => upload.goes_to(Place::Http2(Rc::clone(shared), stream), given),
    }
    let sent = shared.flush().await;
    sent.map_err(|error| Failure { error, again: Again::Idempotent })?;
    loop {
        match shared.next(stream).await {
            Ok(Event::Head { status, headers, .. }) => {
                return Ok((Head { status, reason: String::new(), headers }, Kind::Http2(body)));
            }
            Ok(Event::Reset { code, .. }) => {
                body.has_ended = true;
                return Err(reset(code));
            }
            Ok(_) => {}
            Err(error) => return Err(Failure { error, again: Again::Idempotent }),
        }
    }
}

impl Body {
    pub(super) async fn next(&mut self) -> Result<Vec<u8>, NetError> {
        while !self.has_ended {
            match self.shared.next(self.stream).await? {
                Event::Data { data, .. } if data.is_empty() => {}
                Event::Data { data, .. } => {
                    self.shared.client.borrow_mut().taken(self.stream, data.len());
                    self.shared.flush().await?;
                    return Ok(data);
                }
                Event::End { .. } => self.has_ended = true,
                // Before the end the answer is not whole, also when the server names no error.
                Event::Reset { code, .. } => {
                    self.has_ended = true;
                    return Err(reset(code).error);
                }
                Event::Head { .. } | Event::GoAway { .. } | Event::Failed { .. } => {}
            }
        }
        Ok(Vec::new())
    }
}
