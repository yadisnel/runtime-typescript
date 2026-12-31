//! The requests that the server gives to the `fetch` of a program. The server begins an [`Exchange`] and
//! calls the program, whose `std/web/serve.ts` reads the request by its number and leaves the reply here.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::any::Any;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::poll_fn;
use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use crate::alloc::region;
use crate::calls::{self, Answer};
use crate::crypto_entry::token;
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::fail::string_error;
use crate::string_methods::{list_of, new_string, strings_of};
use crate::trace_context;
use crate::turns::Owner;
use crate::unwind::throwing;
use crate::url_entry::text;

/// The parts of a request that are texts, by their number in `std/web/serve.ts`.
const METHOD: i64 = 0;
const URL: i64 = 1;
const ADDRESS: i64 = 3;
const NONCE: i64 = 4;
const TRACE: i64 = 5;
/// The random bytes of a nonce.
const NONCE_BYTES: usize = 16;
const INTERNAL_ERROR: u16 = 500;

/// A request as the server read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Received {
    /// The method, as it came.
    pub method: String,
    /// The whole URL, as a `URL` writes it.
    pub url: String,
    /// The address of the client.
    pub address: String,
    /// The names and the values of the headers, with a character for each byte.
    pub headers: Vec<(String, String)>,
    /// The bytes of the body.
    pub body: Vec<u8>,
    /// Whether the body passes its limit, so its client waits for the program to take it.
    pub is_large: bool,
}

/// What the program answers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    /// The status, from 200 to 599, or 101 for a WebSocket.
    pub status: u16,
    /// The text of the status; empty for the usual one.
    pub reason: String,
    /// The names and the values of the headers.
    pub headers: Vec<(String, String)>,
    /// The bytes of the body.
    pub body: Vec<u8>,
}

/// The error that a request ended with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// The status of the answer, from 400 to 599.
    pub status: u16,
    /// What the client reads about it; empty when it is told nothing.
    pub detail: String,
    /// The names and the values of the headers of the answer.
    pub headers: Vec<(String, String)>,
    /// What the log says; empty when it says nothing.
    pub stack: String,
}

impl Failure {
    /// An error of the program, whose stack is `stack`: a 500 that says nothing of it.
    #[must_use]
    pub fn of_program(stack: String) -> Self {
        Self { status: INTERNAL_ERROR, detail: String::new(), headers: Vec::new(), stack }
    }
}

/// Whether the log has a line of a request, when its program says it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Logged {
    /// As the project sets it.
    #[default]
    Usual,
    /// One at the level with this number.
    At(u8),
    /// None.
    Never,
}

/// What the program says of a request for its line of the log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note {
    /// The pattern of its route.
    pub route: Option<String>,
    /// Whether there is a line.
    pub logged: Logged,
}

/// A request that the program has not answered yet, and then its reply.
#[derive(Debug, Default)]
struct Open {
    received: Received,
    /// Whose turns run its code.
    owner: Owner,
    /// The nonce of its scripts, once the program has asked for it.
    nonce: Option<String>,
    /// The id of the trace that it belongs to, once somebody has asked for it.
    trace: Option<String>,
    /// What the program says for the log.
    note: Note,
    /// The links of its page that its client does not know yet.
    hints: Vec<String>,
    reply: Option<Result<Reply, Failure>>,
    /// Whether it has had its reply, which the server may have taken already.
    is_ended: bool,
    /// The milliseconds that it has, when the program says so.
    limit_ms: Option<u64>,
    /// The work of the program that goes on after the reply.
    works: usize,
    /// The parts of its body that the program is still giving.
    streams: usize,
    /// Why nobody waits for its reply.
    left: Option<Left>,
    /// How many wait to know it.
    watches: usize,
    /// What the server keeps with it.
    kept: Vec<Rc<dyn Any>>,
    /// Who waits for a change.
    waits: Vec<Waker>,
}

/// Why nobody waits for a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// The client has gone.
    Client,
    /// The program is late.
    Time,
    /// The request has ended, and nobody waited for the operation.
    End,
}

impl Left {
    /// What the program gets instead of the answer of an operation that this stopped: the number of the reason, and no text.
    #[must_use]
    pub fn answer(self) -> Answer {
        Answer::of_numbers(vec![match self {
            Self::Client => 1,
            Self::Time => 2,
            Self::End => 3,
        }])
    }
}

impl Open {
    /// Keeps the first reply, and wakes who waits for it; whether this is the first one.
    fn end(&mut self, reply: Result<Reply, Failure>) -> bool {
        let is_first = !std::mem::replace(&mut self.is_ended, true);
        if is_first {
            self.reply = Some(reply);
        }
        self.wake();
        is_first
    }

    /// The trace that its headers say, or a new one.
    fn trace(&mut self) -> String {
        let headers = &self.received.headers;
        let own = || trace_context::told(headers).unwrap_or_else(trace_context::begun);
        self.trace.get_or_insert_with(own).clone()
    }

    fn wake(&mut self) {
        self.waits.drain(..).for_each(Waker::wake);
    }

    /// Wakes the task of `context` at the next change.
    fn wait(&mut self, context: &Context<'_>) {
        if !self.waits.iter().any(|waker| waker.will_wake(context.waker())) {
            self.waits.push(context.waker().clone());
        }
    }
}

thread_local! {
    /// The requests of the core, by their number.
    static OPEN: RefCell<HashMap<i64, Open>> = RefCell::default();
    /// The number of the last request. None is used twice: a program that answers late, when its client has left, would
    /// answer the request of another one.
    static LAST: Cell<i64> = const { Cell::new(0) };
    /// The request that the program takes next.
    static NEXT: Cell<i64> = const { Cell::new(0) };
}

/// A request from the time it is read until its reply is written; it is forgotten when this drops.
#[derive(Debug)]
pub struct Exchange(i64);

impl Exchange {
    /// Keeps `received` for the program, whose code for it runs in the turns of `owner`.
    #[must_use]
    pub fn new(received: Received, owner: Owner) -> Self {
        let id = LAST.get() + 1;
        LAST.set(id);
        OPEN.with_borrow_mut(|all| all.insert(id, Open { received, owner, ..Open::default() }));
        Self(id)
    }

    /// Makes this request the one that the program takes. The call of the program comes right after.
    pub fn offer(&self) {
        NEXT.set(self.0);
    }

    /// The nonce of the scripts of the answer, when the program has asked for it.
    #[must_use]
    pub fn nonce(&self) -> Option<String> {
        with_request(self.0, |open| open.nonce.clone())
    }

    /// The id of the trace that the request belongs to.
    #[must_use]
    pub fn trace(&self) -> String {
        with_request(self.0, Open::trace)
    }

    /// Takes the links of the page that the program has told since the last time.
    #[must_use]
    pub fn take_hints(&self) -> Vec<String> {
        with_request(self.0, |open| std::mem::take(&mut open.hints))
    }

    /// What the program has said for the log.
    #[must_use]
    pub fn note(&self) -> Note {
        with_request(self.0, |open| open.note.clone())
    }

    /// The reply, when the program gives it, or the error that ended its `fetch`. It is given once.
    ///
    /// # Errors
    ///
    /// [`Failure`] with the stack of the error.
    pub async fn reply(&self) -> Result<Reply, Failure> {
        poll_fn(|context| {
            let given = with_request(self.0, |open| {
                if open.reply.is_none() {
                    open.wait(context);
                }
                open.reply.take()
            });
            given.map_or(Poll::Pending, Poll::Ready)
        })
        .await
    }

    /// Waits until the request has its reply, which stays for [`Self::reply`].
    pub async fn answered(&self) {
        self.once(|open| open.is_ended).await;
    }

    /// Waits until the request has its reply, which stays for [`Self::reply`], and no work of the program is left.
    pub async fn over(&self) {
        self.once(|open| open.is_ended && open.works == 0 && open.streams == 0).await;
    }

    /// Leaves `thing` with the request, as [`keep`].
    pub fn keep(&self, thing: Rc<dyn Any>) {
        keep(self.0, thing);
    }

    /// What [`keep`] left at `place`, when it is a `T`.
    #[must_use]
    pub fn kept<T: 'static>(&self, place: usize) -> Option<Rc<T>> {
        kept(self.0, place)
    }

    /// The first `T` that [`keep`] left with the request.
    #[must_use]
    pub fn kept_of<T: 'static>(&self) -> Option<Rc<T>> {
        kept_of(self.0)
    }

    /// Calls `reader` with the request.
    pub fn read<R: Default>(&self, reader: impl FnOnce(&Received) -> R) -> R {
        read(self.0, reader)
    }

    /// The milliseconds that the program has given to the request.
    #[must_use]
    pub fn limit_ms(&self) -> Option<u64> {
        with_request(self.0, |open| open.limit_ms)
    }

    /// Whether the program is still giving the body of its reply, whose time does not count.
    #[must_use]
    pub fn is_streaming(&self) -> bool {
        with_request(self.0, |open| open.streams > 0)
    }

    /// Ends the request with an error of the server.
    pub fn refuse(&self, status: u16) {
        end(self.0, Err(Failure { status, ..Failure::of_program(String::new()) }));
    }

    /// Says that nobody waits for the reply, or for the work after it. The first reason counts.
    pub fn leave(&self, left: Left) {
        leave(self.0, left);
    }

    /// Waits until the code that asked with [`left`] knows the reason.
    pub async fn told(&self) {
        self.once(|open| open.watches == 0).await;
    }

    /// Stops the operations that follow the request, which has ended, and waits for those that the program may not leave in
    /// the middle. After `grace` ends the program starts no more.
    pub async fn settle(&self, grace: impl Future<Output = ()>) {
        let (owner, left) = with_request(self.0, |open| (open.owner, open.left));
        let left = left.unwrap_or(Left::End);
        calls::leave(owner, left);
        let (mut settled, mut grace) = (pin!(calls::settled(owner)), pin!(grace));
        let is_settled = poll_fn(|context| match settled.as_mut().poll(context) {
            Poll::Ready(()) => Poll::Ready(true),
            Poll::Pending => grace.as_mut().poll(context).map(|()| false),
        });
        if !is_settled.await {
            calls::refuse(owner, left);
            settled.await;
        }
    }

    /// Stops the operations of the program for the request, which has ended. Its reply stays.
    pub fn close(&self) {
        calls::end_of(with_request(self.0, |open| open.owner));
    }

    /// Ready when `is_so` holds for the request.
    async fn once(&self, is_so: fn(&Open) -> bool) {
        poll_fn(|context| {
            let holds = with_request(self.0, |open| {
                let holds = is_so(open);
                if !holds {
                    open.wait(context);
                }
                holds
            });
            if holds { Poll::Ready(()) } else { Poll::Pending }
        })
        .await;
    }
}

impl Drop for Exchange {
    fn drop(&mut self) {
        if let Some(open) = OPEN.with_borrow_mut(|all| all.remove(&self.0)) {
            calls::end_of(open.owner);
        }
    }
}

/// Calls `read` with the request `id`; the default value when the server has forgotten it, as after its client left.
fn with_request<R: Default>(id: i64, read: impl FnOnce(&mut Open) -> R) -> R {
    OPEN.with_borrow_mut(|all| all.get_mut(&id).map(read).unwrap_or_default())
}

/// Calls `read` with the request `id`; the default value when it has ended.
pub fn read<R: Default>(id: i64, read: impl FnOnce(&Received) -> R) -> R {
    with_request(id, |open| read(&open.received))
}

/// Ends the request `id` with the reply of the program or with its error. Only the first one counts.
pub fn end(id: i64, reply: Result<Reply, Failure>) {
    with_request(id, |open| open.end(reply));
}

/// Gives the request `id` so many milliseconds from its start.
pub fn set_limit(id: i64, limit_ms: u64) {
    with_request(id, |open| {
        open.limit_ms = Some(limit_ms);
        open.wake();
    });
}

/// Says that the request `id` is of the route with the pattern `route`.
pub fn set_route(id: i64, route: String) {
    with_request(id, |open| open.note.route = Some(route));
}

/// Tells the client of the request `id` the links of its page, before the answer.
pub fn hint(id: i64, links: Vec<String>) {
    with_request(id, |open| open.hints.extend(links));
}

/// Says whether the log has a line of the request `id`.
pub fn set_logged(id: i64, logged: Logged) {
    with_request(id, |open| open.note.logged = logged);
}

/// Says that nobody waits for the reply of the request `id`, as [`Exchange::leave`].
pub fn leave(id: i64, left: Left) {
    let owner = with_request(id, |open| {
        if open.left.is_some() {
            return None;
        }
        open.left = Some(left);
        open.wake();
        Some(open.owner)
    });
    if let Some(owner) = owner {
        calls::leave(owner, left);
    }
}

/// Keeps the request `id` after its reply until [`end_stream`], and does not count its time.
pub fn begin_stream(id: i64) {
    with_request(id, |open| open.streams += 1);
}

/// Ends what [`begin_stream`] keeps.
pub fn end_stream(id: i64) {
    with_request(id, |open| {
        open.streams = open.streams.saturating_sub(1);
        open.wake();
    });
}

/// Leaves `thing` with the request `id` until it is forgotten, and gives its place; nothing when it is already.
pub fn keep(id: i64, thing: Rc<dyn Any>) -> Option<usize> {
    with_request(id, |open| {
        open.kept.push(thing);
        Some(open.kept.len() - 1)
    })
}

/// What [`keep`] left at `place` with the request `id`, when it is a `T`.
#[must_use]
pub fn kept<T: 'static>(id: i64, place: usize) -> Option<Rc<T>> {
    with_request(id, |open| open.kept.get(place).cloned()).and_then(|kept| kept.downcast().ok())
}

/// The first `T` that [`keep`] left with the request `id`.
#[must_use]
pub fn kept_of<T: 'static>(id: i64) -> Option<Rc<T>> {
    with_request(id, |open| open.kept.iter().find_map(|kept| Rc::clone(kept).downcast().ok()))
}

/// The bytes of the body of the request `id`, which are given once.
#[must_use]
pub fn take_body(id: i64) -> Vec<u8> {
    with_request(id, |open| std::mem::take(&mut open.received.body))
}

/// Keeps the request `id` after its reply until [`release`].
pub fn hold(id: i64) {
    with_request(id, |open| open.works += 1);
}

/// Ends what [`hold`] keeps.
pub fn release(id: i64) {
    with_request(id, |open| {
        open.works = open.works.saturating_sub(1);
        open.wake();
    });
}

/// Why nobody waits for the request `id`, once that is so; nothing when the server has forgotten the request.
pub async fn left(id: i64) -> Option<Left> {
    let mut watch = Watch { id, is_counted: false };
    poll_fn(|context| {
        OPEN.with_borrow_mut(|all| {
            let Some(open) = all.get_mut(&id) else { return Poll::Ready(None) };
            if open.left.is_none() {
                open.wait(context);
                if !std::mem::replace(&mut watch.is_counted, true) {
                    open.watches += 1;
                }
                return Poll::Pending;
            }
            Poll::Ready(open.left)
        })
    })
    .await
}

/// Why nobody waits for the request `id` now, when that is so.
#[must_use]
pub fn left_now(id: i64) -> Option<Left> {
    with_request(id, |open| open.left)
}

/// One that waits in [`left`].
struct Watch {
    id: i64,
    is_counted: bool,
}

impl Drop for Watch {
    fn drop(&mut self) {
        if self.is_counted {
            with_request(self.id, |open| {
                open.watches -= 1;
                open.wake();
            });
        }
    }
}

/// Ends the request of `owner` with an error that its code threw where nothing waits for it. `false` when
/// there is none, as for the code of the core, or when it had its reply.
pub fn end_of(owner: Owner, failure: Failure) -> bool {
    OPEN.with_borrow_mut(|all| {
        let open = all.values_mut().find(|open| owner != Owner::CORE && open.owner == owner);
        open.is_some_and(|open| open.end(Err(failure)))
    })
}

/// What is known of the request of `owner`: its method, its URL, the address of its client, the pattern of its route and
/// its trace. They are empty when there is none.
pub(crate) fn facts_of(owner: Owner) -> [String; 5] {
    OPEN.with_borrow_mut(|all| {
        let open = all.values_mut().find(|open| owner != Owner::CORE && open.owner == owner);
        open.map(|open| {
            let Received { method, url, address, .. } = open.received.clone();
            [method, url, address, open.note.route.clone().unwrap_or_default(), open.trace()]
        })
        .unwrap_or_default()
    })
}

/// The number of the request that the server has just given.
#[unsafe(no_mangle)]
pub extern "C" fn rt_request_taken() -> i64 {
    NEXT.get()
}

unsafe extern "C" fn text_part(id: i64, part: i64, to: u8) -> *mut u8 {
    let shown = with_request(id, |open| match part {
        METHOD => open.received.method.clone(),
        URL => open.received.url.clone(),
        ADDRESS => open.received.address.clone(),
        // Without random bytes it is empty, and no browser runs a script for an empty nonce.
        NONCE => open.nonce.get_or_insert_with(|| token(NONCE_BYTES).unwrap_or_default()).clone(),
        TRACE => open.trace(),
        _ => String::new(),
    });
    or_throw(new_string(shown.as_bytes(), region(to)), string_error)
}

unsafe extern "C" fn headers(id: i64, to: u8) -> *mut u8 {
    let texts: Vec<String> = with_request(id, |open| {
        open.received.headers.iter().flat_map(|(name, value)| [name.clone(), value.clone()]).collect()
    });
    or_throw(list_of(&texts, region(to)), string_error)
}

/// Whether the request `id` has a body, here or on its way.
#[unsafe(no_mangle)]
pub extern "C" fn rt_request_has_body(id: i64) -> u8 {
    u8::from(read(id, |received| received.is_large || !received.body.is_empty()))
}

/// The names and the values of `headers`, which has them one after the other.
///
/// # Safety
///
/// `headers` is a live array of strings.
unsafe fn pairs_of(headers: *mut u8) -> Vec<(String, String)> {
    // SAFETY: the caller's contract.
    let texts: Vec<Cow<'_, str>> =
        unsafe { strings_of(object(headers)).iter().map(|string| text(string.as_ptr())).collect() };
    let (pairs, _) = texts.as_chunks::<2>();
    pairs.iter().map(|[name, value]| (name.to_string(), value.to_string())).collect()
}

/// Answers the request `id`.
///
/// # Safety
///
/// `reason` and `body` are live strings, and `headers` a live array of strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_request_answer(id: i64, status: i64, reason: *mut u8, headers: *mut u8, body: *mut u8) {
    // SAFETY: the caller's contract.
    let (reason, body) = unsafe { (text(reason), text(body)) };
    let reply = Reply {
        status: u16::try_from(status).unwrap_or_default(),
        reason: reason.into_owned(),
        // SAFETY: as above.
        headers: unsafe { pairs_of(headers) },
        body: body.into_owned().into_bytes(),
    };
    end(id, Ok(reply));
}

/// Ends the request `id` with an error: its status, what the client reads about it, the headers of the answer and what
/// the log says.
///
/// # Safety
///
/// `detail` and `stack` are live strings, and `headers` a live array of strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_request_fail(id: i64, status: i64, detail: *mut u8, headers: *mut u8, stack: *mut u8) {
    // SAFETY: the caller's contract.
    let (detail, headers, stack) = unsafe { (text(detail), pairs_of(headers), text(stack)) };
    let status = u16::try_from(status).unwrap_or(INTERNAL_ERROR);
    end(id, Err(Failure { status, detail: detail.into_owned(), headers, stack: stack.into_owned() }));
}

throwing! {
    /// The part `part` of the request `id`: its method, its URL, the address of its client, the nonce of
    /// its scripts or the id of its trace.
    fn rt_request_part(id: i64, part: i64, region: u8) -> *mut u8 = text_part;
}
throwing! {
    /// The names and the values of the headers of the request `id`, one after the other.
    fn rt_request_headers(id: i64, region: u8) -> *mut u8 = headers;
}

pub(crate) fn request_entry_points() -> [EntryPoint; 6] {
    named![
        rt_request_answer,
        rt_request_fail,
        rt_request_has_body,
        rt_request_headers,
        rt_request_part,
        rt_request_taken
    ]
}
