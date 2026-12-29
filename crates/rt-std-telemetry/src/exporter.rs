//! The thread that sends the spans of every core to a collector (FR-005), so that no core waits for it.

use std::io;
use std::pin::pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rt_std_http::client::policy::Policy;
use rt_std_http::client::proxy::Proxies;
use rt_std_http::client::{Client, Options as ClientOptions, Request};

use crate::otlp::Encoding;
use crate::spans::{Attributes, Buffer, MOST, Span};

/// The most spans of a request.
const BATCH: usize = 512;
/// How many spans in the buffer of a core wake the thread before its time.
const MANY: usize = MOST / 2;
/// How long a request may take.
const TIMEOUT: Duration = Duration::from_secs(10);
/// How many times a request goes, and the wait after the first time, which doubles each time.
const ATTEMPTS: u32 = 5;
const FIRST_WAIT: Duration = Duration::from_secs(1);
/// The most that a collector makes the thread wait with `Retry-After`.
const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// Where the spans go, and how.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Whether the collector speaks TLS.
    pub is_tls: bool,
    /// The host, with brackets when it is an IPv6 address.
    pub host: String,
    /// The port.
    pub port: u16,
    /// The path of the traces, with its query.
    pub path: String,
    /// The headers of the program, as a key of the collector.
    pub headers: Vec<(String, String)>,
    /// How the spans are written.
    pub encoding: Encoding,
    /// What the program is.
    pub resource: Attributes,
    /// The time between two requests.
    pub interval: Duration,
}

struct State {
    buffers: Vec<Arc<Buffer>>,
    options: Options,
    /// How many flushes were asked for, and how many of them are done.
    asked: u64,
    done: u64,
    is_full: bool,
    is_ending: bool,
}

struct Shared {
    state: Mutex<State>,
    /// Something for the thread, and a flush that is done.
    work: Condvar,
    flushed: Condvar,
    /// The spans that no collector took.
    lost: AtomicU64,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for `time`, or until the program ends. Gives whether it does.
    fn pause(&self, time: Duration) -> bool {
        let waited = self.work.wait_timeout_while(self.state(), time, |state| !state.is_ending);
        waited.unwrap_or_else(PoisonError::into_inner).0.is_ending
    }
}

/// The thread, which ends when this is dropped, once it has sent what there is.
pub struct Exporter {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

/// The buffer of a core, whose spans the thread sends.
pub struct CoreSpans {
    buffer: Arc<Buffer>,
    shared: Arc<Shared>,
}

impl CoreSpans {
    /// Leaves a span for the thread.
    pub fn push(&self, span: Span) {
        if self.buffer.push(span) == MANY {
            self.shared.state().is_full = true;
            self.shared.work.notify_all();
        }
    }
}

impl Exporter {
    /// Starts the thread.
    ///
    /// # Errors
    ///
    /// When the system gives no thread.
    pub fn start(options: Options) -> io::Result<Self> {
        let state = State { buffers: Vec::new(), options, asked: 0, done: 0, is_full: false, is_ending: false };
        let (work, flushed) = (Condvar::new(), Condvar::new());
        let shared = Arc::new(Shared { state: Mutex::new(state), work, flushed, lost: AtomicU64::new(0) });
        let of_thread = Arc::clone(&shared);
        let thread = thread::Builder::new().name("rt-otlp".to_owned()).spawn(move || run(&of_thread))?;
        Ok(Self { shared, thread: Some(thread) })
    }

    /// A buffer for a core.
    #[must_use]
    pub fn core(&self) -> CoreSpans {
        let buffer = Arc::new(Buffer::default());
        self.shared.state().buffers.push(Arc::clone(&buffer));
        CoreSpans { buffer, shared: Arc::clone(&self.shared) }
    }

    /// Changes where the next spans go, and how.
    pub fn set_options(&self, options: Options) {
        self.shared.state().options = options;
        self.shared.work.notify_all();
    }

    /// Returns when the spans of now have gone or are lost.
    pub fn flush(&self) {
        let mut state = self.shared.state();
        state.asked += 1;
        let asked = state.asked;
        self.shared.work.notify_all();
        while state.done < asked {
            state = self.shared.flushed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// How many spans never got to a collector: those that found a full buffer and those that no collector took.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        let of_buffers: u64 = self.shared.state().buffers.iter().map(|buffer| buffer.dropped()).sum();
        of_buffers + self.shared.lost.load(Ordering::Relaxed)
    }
}

impl Drop for Exporter {
    fn drop(&mut self) {
        self.shared.state().is_ending = true;
        self.shared.work.notify_all();
        if let Some(thread) = self.thread.take() {
            // A panic of the thread was already reported.
            let _ = thread.join();
        }
    }
}

fn run(shared: &Shared) {
    // The collector is of whoever runs the program, so it may be in a private network. A wrong proxy of the environment
    // is an error of `rt:http`, which says so.
    let proxies = Proxies::from_environment(|name| std::env::var(name).ok()).unwrap_or_default();
    let policy = Policy { allow_private: true, ..Policy::default() };
    let client = Client::new(ClientOptions { proxies, policy, ..ClientOptions::default() });
    loop {
        let state = shared.state();
        let interval = state.options.interval;
        let is_quiet = |state: &mut State| !state.is_ending && !state.is_full && state.done == state.asked;
        let waited = shared.work.wait_timeout_while(state, interval, is_quiet);
        let mut state = waited.unwrap_or_else(PoisonError::into_inner).0;
        state.is_full = false;
        let (asked, is_ending, options) = (state.asked, state.is_ending, state.options.clone());
        let spans: Vec<Span> = state.buffers.iter().flat_map(|buffer| buffer.take()).collect();
        drop(state);
        for batch in spans.chunks(BATCH) {
            if !deliver(shared, &client, &options, batch) {
                shared.lost.fetch_add(batch.len() as u64, Ordering::Relaxed);
            }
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
    Taken,
    Refused,
    /// It may take the request later, after the time that it says.
    Later(Option<Duration>),
}

/// Sends some spans, again while the collector may take them. When the program ends they go only once more.
fn deliver(shared: &Shared, client: &Client, options: &Options, spans: &[Span]) -> bool {
    let request = Request {
        method: "POST".to_owned(),
        is_tls: options.is_tls,
        host: options.host.clone(),
        port: options.port,
        path: options.path.clone(),
        headers: [("content-type".to_owned(), options.encoding.content_type().to_owned())]
            .into_iter()
            .chain(options.headers.iter().cloned())
            .collect(),
        body: options.encoding.write(&options.resource, spans),
        redirected_from: None,
    };
    let mut wait = FIRST_WAIT;
    for attempt in 1..=ATTEMPTS {
        let said = match send(client, &request) {
            Outcome::Taken => return true,
            Outcome::Refused => return false,
            Outcome::Later(said) => said,
        };
        if attempt == ATTEMPTS || shared.state().is_ending {
            return false;
        }
        shared.pause(said.unwrap_or_else(|| jittered(wait)).min(LONGEST_WAIT));
        wait *= 2;
    }
    false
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
        while !body.next().await?.is_empty() {}
        Ok::<_, rt_std_net::NetError>(head)
    };
    match pin!(sending).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(Ok(head)) => {
            let after = head.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case("retry-after"));
            outcome(head.status, after.and_then(|(_, value)| value.trim().parse().ok()).map(Duration::from_secs))
        }
        Poll::Ready(Err(_)) | Poll::Pending => Outcome::Later(None),
    }
}

/// What a status says (OTLP 1.3, "Failures" of OTLP/HTTP).
fn outcome(status: u16, after: Option<Duration>) -> Outcome {
    match status {
        200..=299 => Outcome::Taken,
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
        assert_eq!([outcome(200, None), outcome(202, after)], [Outcome::Taken, Outcome::Taken]);
        assert_eq!([outcome(400, after), outcome(500, None)], [Outcome::Refused, Outcome::Refused]);
        assert_eq!([outcome(503, after), outcome(429, None)], [Outcome::Later(after), Outcome::Later(None)]);
    }

    #[test]
    fn a_wait_is_at_least_a_half() {
        for _ in 0..50 {
            let time = jittered(Duration::from_secs(4));
            assert!((Duration::from_secs(2)..=Duration::from_secs(4)).contains(&time), "{time:?}");
        }
    }
}
