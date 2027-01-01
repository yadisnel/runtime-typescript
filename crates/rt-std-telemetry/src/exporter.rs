//! The threads that send what the cores leave to a collector, so that no core waits for it: one for the spans and
//! another one for the reports of errors.

use std::fmt::Debug;
use std::io;
use std::pin::pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rt_std_http::client::policy::Policy;
use rt_std_http::client::proxy::Proxies;
use rt_std_http::client::{Client, Content, Options as ClientOptions, Request};

use crate::otlp::{self, Encoding};
use crate::spans::{Attributes, Buffer, MOST, Span};

/// The most spans of a request.
const SPANS: usize = 512;

/// What a thread sends.
pub trait Item: Send + 'static {
    /// How it is written.
    type Encoding: Clone + Debug + PartialEq + Send;
    /// The name of its thread.
    const THREAD: &'static str;
    /// What they are, for a message.
    const NAME: &'static str;
    /// The most of them that wait in a core. The thread sends them without its interval when there are half of them.
    const MOST: usize;
    /// The most of them in a request.
    const BATCH: usize;

    /// The `Content-Type` and the body of the request with `items`, of the program that `resource` describes.
    fn body(encoding: &Self::Encoding, resource: &Attributes, items: &[Self]) -> (&'static str, Vec<u8>)
    where
        Self: Sized;

    /// How many items of a request a collector says that it rejected, in the body of the answer with which it took it.
    fn rejected(encoding: &Self::Encoding, answer: &[u8]) -> u64;
}

impl Item for Span {
    type Encoding = Encoding;
    const THREAD: &'static str = "rt-otlp";
    const NAME: &'static str = "spans";
    const MOST: usize = MOST;
    const BATCH: usize = SPANS;

    fn body(encoding: &Encoding, resource: &Attributes, items: &[Self]) -> (&'static str, Vec<u8>) {
        (encoding.content_type(), encoding.write(resource, items))
    }

    fn rejected(encoding: &Encoding, answer: &[u8]) -> u64 {
        otlp::rejected(*encoding, "rejectedSpans", answer)
    }
}

/// The time between two warnings of what is lost.
const BETWEEN_WARNINGS: Duration = Duration::from_secs(60);
/// How long a request may take.
const TIMEOUT: Duration = Duration::from_secs(10);
/// How many times a request goes, and the wait after the first time, which doubles each time.
const ATTEMPTS: u32 = 5;
const FIRST_WAIT: Duration = Duration::from_secs(1);
/// The most that a collector makes the thread wait with `Retry-After`.
const LONGEST_WAIT: Duration = Duration::from_secs(30);
/// The most bytes that count of the answer of a collector, which has only a message.
const LONGEST_ANSWER: usize = 64 * 1024;

/// Where the items go, and how.
#[derive(Clone, Debug, PartialEq)]
pub struct Options<E = Encoding> {
    /// Whether the collector speaks TLS.
    pub is_tls: bool,
    /// The host, with brackets when it is an IPv6 address.
    pub host: String,
    /// The port.
    pub port: u16,
    /// The path, with its query.
    pub path: String,
    /// The headers of the program, as a key of the collector.
    pub headers: Vec<(String, String)>,
    /// How the items are written.
    pub encoding: E,
    /// What the program is.
    pub resource: Attributes,
    /// The time between two requests.
    pub interval: Duration,
}

struct State<T: Item> {
    buffers: Vec<Arc<Buffer<T>>>,
    options: Options<T::Encoding>,
    /// How many flushes were asked for, and how many of them are done.
    asked: u64,
    done: u64,
    is_full: bool,
    is_ending: bool,
}

struct Shared<T: Item> {
    state: Mutex<State<T>>,
    /// Something for the thread, and a flush that is done.
    work: Condvar,
    flushed: Condvar,
    /// The items that no collector took.
    lost: AtomicU64,
}

impl<T: Item> Shared<T> {
    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many items never got to a collector.
    fn dropped(&self) -> u64 {
        let of_buffers: u64 = self.state().buffers.iter().map(|buffer| buffer.dropped()).sum();
        of_buffers + self.lost.load(Ordering::Relaxed)
    }

    /// Waits for `time`, or until the program ends. Gives whether it does.
    fn pause(&self, time: Duration) -> bool {
        let waited = self.work.wait_timeout_while(self.state(), time, |state| !state.is_ending);
        waited.unwrap_or_else(PoisonError::into_inner).0.is_ending
    }
}

/// What was said of the items that are lost.
#[derive(Default)]
struct Warnings {
    last: Option<Instant>,
    said: u64,
}

impl Warnings {
    /// How many items to tell at `now`, when `dropped` are lost: at most once in a time, and what is left at the end.
    fn due(&mut self, dropped: u64, now: Instant, is_ending: bool) -> Option<u64> {
        let is_soon = self.last.is_some_and(|last| now.duration_since(last) < BETWEEN_WARNINGS);
        let untold = dropped.saturating_sub(self.said);
        if untold == 0 || (is_soon && !is_ending) {
            return None;
        }
        *self = Self { last: Some(now), said: dropped };
        Some(untold)
    }
}

/// The thread, which ends when this is dropped, once it has sent what there is.
pub struct Exporter<T: Item> {
    shared: Arc<Shared<T>>,
    thread: Option<JoinHandle<()>>,
}

/// The buffer of a core, whose items the thread sends.
pub struct Outbox<T: Item> {
    buffer: Arc<Buffer<T>>,
    shared: Arc<Shared<T>>,
}

impl<T: Item> Outbox<T> {
    /// Leaves an item for the thread.
    pub fn push(&self, item: T) {
        if self.buffer.push(item) == T::MOST / 2 {
            self.shared.state().is_full = true;
            self.shared.work.notify_all();
        }
    }
}

impl<T: Item> Exporter<T> {
    /// Starts the thread.
    ///
    /// # Errors
    ///
    /// When the system gives no thread.
    pub fn start(options: Options<T::Encoding>) -> io::Result<Self> {
        let state = State { buffers: Vec::new(), options, asked: 0, done: 0, is_full: false, is_ending: false };
        let (work, flushed) = (Condvar::new(), Condvar::new());
        let shared = Arc::new(Shared { state: Mutex::new(state), work, flushed, lost: AtomicU64::new(0) });
        let of_thread = Arc::clone(&shared);
        let thread = thread::Builder::new().name(T::THREAD.to_owned()).spawn(move || run(&of_thread))?;
        Ok(Self { shared, thread: Some(thread) })
    }

    /// A buffer for a core.
    #[must_use]
    pub fn core(&self) -> Outbox<T> {
        let buffer = Arc::new(Buffer::new(T::MOST));
        self.shared.state().buffers.push(Arc::clone(&buffer));
        Outbox { buffer, shared: Arc::clone(&self.shared) }
    }

    /// Changes where the next items go, and how.
    pub fn set_options(&self, options: Options<T::Encoding>) {
        self.shared.state().options = options;
        self.shared.work.notify_all();
    }

    /// Returns when the items of now have gone or are lost.
    pub fn flush(&self) {
        let mut state = self.shared.state();
        state.asked += 1;
        let asked = state.asked;
        self.shared.work.notify_all();
        while state.done < asked {
            state = self.shared.flushed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// How many items never got to a collector: those that found a full buffer and those that no collector took.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.shared.dropped()
    }
}

impl<T: Item> Drop for Exporter<T> {
    fn drop(&mut self) {
        self.shared.state().is_ending = true;
        self.shared.work.notify_all();
        if let Some(thread) = self.thread.take() {
            // A panic of the thread was already reported.
            let _ = thread.join();
        }
    }
}

fn run<T: Item>(shared: &Shared<T>) {
    // The collector is of whoever runs the program, so it may be in a private network. A wrong proxy of the environment
    // is an error of `rt:http`, which says so.
    let proxies = Proxies::from_environment(|name| std::env::var(name).ok()).unwrap_or_default();
    let policy = Policy { allow_private: true, ..Policy::default() };
    let client = Client::new(ClientOptions { proxies, policy, ..ClientOptions::default() });
    let mut warnings = Warnings::default();
    loop {
        let state = shared.state();
        let interval = state.options.interval;
        let is_quiet = |state: &mut State<T>| !state.is_ending && !state.is_full && state.done == state.asked;
        let waited = shared.work.wait_timeout_while(state, interval, is_quiet);
        let mut state = waited.unwrap_or_else(PoisonError::into_inner).0;
        state.is_full = false;
        let (asked, is_ending, options) = (state.asked, state.is_ending, state.options.clone());
        let items: Vec<T> = state.buffers.iter().flat_map(|buffer| buffer.take()).collect();
        drop(state);
        let mut lost = 0;
        for batch in items.chunks(T::BATCH) {
            // The program does not wait at its end for each one that a collector that is not there would lose.
            let is_given_up = is_ending && lost > 0;
            lost += if is_given_up { batch.len() as u64 } else { deliver(shared, &client, &options, batch) };
        }
        shared.lost.fetch_add(lost, Ordering::Relaxed);
        if let Some(count) = warnings.due(shared.dropped(), Instant::now(), is_ending) {
            eprintln!("warning: {count} {} of the program did not get to {}:{}", T::NAME, options.host, options.port);
        }
        shared.state().done = asked;
        shared.flushed.notify_all();
        if is_ending {
            return;
        }
    }
}

/// What a collector did with a request.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// It took the request, and its answer has this body.
    Taken(Vec<u8>),
    Refused,
    /// It may take the request later, after the time that it says.
    Later(Option<Duration>),
}

/// Sends some items, again while the collector may take them, and gives how many are lost. When the program ends they go
/// only once more.
fn deliver<T: Item>(shared: &Shared<T>, client: &Client, options: &Options<T::Encoding>, items: &[T]) -> u64 {
    let all = items.len() as u64;
    let (content_type, body) = T::body(&options.encoding, &options.resource, items);
    let request = Request {
        method: "POST".to_owned(),
        is_tls: options.is_tls,
        host: options.host.clone(),
        port: options.port,
        path: options.path.clone(),
        headers: [("content-type".to_owned(), content_type.to_owned())]
            .into_iter()
            .chain(options.headers.iter().cloned())
            .collect(),
        body: Content::Whole(body.into()),
        redirected_from: None,
    };
    let mut wait = FIRST_WAIT;
    for attempt in 1..=ATTEMPTS {
        let said = match send(client, &request) {
            Outcome::Taken(answer) => return T::rejected(&options.encoding, &answer).min(all),
            Outcome::Refused => return all,
            Outcome::Later(said) => said,
        };
        if attempt == ATTEMPTS || shared.state().is_ending {
            return all;
        }
        shared.pause(said.unwrap_or_else(|| jittered(wait)).min(LONGEST_WAIT));
        wait *= 2;
    }
    all
}

/// Between a half and the whole of a time, so that the programs that lost a collector do not go back to it at once.
fn jittered(time: Duration) -> Duration {
    let random = rt_std_net::link::random::<4>().map_or(u32::MAX, u32::from_le_bytes);
    time.mul_f64(0.5 + f64::from(random) / f64::from(u32::MAX) / 2.0)
}

/// Sends a request, for which this thread waits: it has no core, so what the client asks of the system ends at once.
fn send(client: &Client, request: &Request) -> Outcome {
    let sending = async {
        let (head, mut body) = client.send(request, Some(TIMEOUT)).await?;
        let mut answer = Vec::new();
        loop {
            let part = body.next().await?;
            if part.is_empty() {
                return Ok::<_, rt_std_net::NetError>((head, answer));
            }
            let room = LONGEST_ANSWER - answer.len();
            answer.extend_from_slice(&part[..part.len().min(room)]);
        }
    };
    match pin!(sending).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(Ok((head, answer))) => {
            let after = head.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case("retry-after"));
            let after = after.and_then(|(_, value)| value.trim().parse().ok()).map(Duration::from_secs);
            outcome(head.status, answer, after)
        }
        Poll::Ready(Err(_)) | Poll::Pending => Outcome::Later(None),
    }
}

/// What a status says (OTLP 1.3, "Failures" of OTLP/HTTP).
fn outcome(status: u16, answer: Vec<u8>, after: Option<Duration>) -> Outcome {
    match status {
        200..=299 => Outcome::Taken(answer),
        429 | 502 | 503 | 504 => Outcome::Later(after),
        _ => Outcome::Refused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_some_statuses_are_for_later() {
        let after = Some(Duration::from_secs(2));
        let of = |status, after| outcome(status, vec![1], after);
        assert_eq!([of(200, None), of(202, after)], [Outcome::Taken(vec![1]), Outcome::Taken(vec![1])]);
        assert_eq!([of(400, after), of(500, None)], [Outcome::Refused, Outcome::Refused]);
        assert_eq!([of(503, after), of(429, None)], [Outcome::Later(after), Outcome::Later(None)]);
    }

    #[test]
    fn what_is_lost_is_told_once_in_a_time_and_at_the_end() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut warnings = Warnings::default();
        assert_eq!(warnings.due(0, after(0), false), None);
        assert_eq!(warnings.due(3, after(1), false), Some(3));
        assert_eq!(warnings.due(5, after(2), false), None);
        // The ones of that time are told after it, also when no more are lost.
        assert_eq!(warnings.due(5, after(61), false), Some(2));
        assert_eq!(warnings.due(5, after(200), false), None);
        assert_eq!(warnings.due(6, after(201), false), Some(1));
        assert_eq!(warnings.due(9, after(202), true), Some(3));
    }

    #[test]
    fn a_wait_is_at_least_a_half() {
        for _ in 0..50 {
            let time = jittered(Duration::from_secs(4));
            assert!((Duration::from_secs(2)..=Duration::from_secs(4)).contains(&time), "{time:?}");
        }
    }
}
