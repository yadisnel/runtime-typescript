//! What `rt dev` tells the browser (`contracts/api-rt-dev.md`): the web sockets of the pages, whose bytes the program
//! passes on over a Unix socket, and the messages that go to all of them.

use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use rt_json_core::{Object, Value, to_string};
use rt_std_http::dev::{CONTROL_LINE, SOCKET_LINE};
use rt_std_http::ws::{Conn, Event, Settings, Side};

use super::pages::{Moved, Step};

/// The longest first line of a connection.
const LINE: u64 = 16;
/// How long a page that does not read may keep the others waiting.
const PATIENCE: Duration = Duration::from_millis(500);
/// The most bytes of a message of the browser, which sends none.
const MAX_MESSAGE: usize = 1 << 10;
const BUFFER: usize = 4 << 10;

/// A message for the pages.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// The build that serves; no number when pages are not to reload.
    Ready(Option<u32>),
    /// A build started.
    Building,
    /// A build failed, with its diagnostics.
    Error(Vec<Value>),
    /// Another process serves.
    Reload,
    /// A style sheet has another text.
    Css(Address),
    /// Islands have other code.
    Islands(Vec<Address>),
}

/// Something of the pages that is at another address since they have their build.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Address {
    /// Where it is.
    pub url: String,
    /// Where it was, for each of its other texts.
    pub before: Vec<String>,
}

impl Address {
    /// Puts in `all` that what was at `old` is at `new` from now on.
    fn moved(all: &mut Vec<Self>, (old, new): &Step) {
        let place = all.iter().position(|one| one.url == *old).unwrap_or_else(|| {
            all.push(Self { url: old.clone(), before: Vec::new() });
            all.len() - 1
        });
        let one = &mut all[place];
        // It may go back to a text that it had.
        one.before.retain(|url| url != new);
        one.before.push(std::mem::replace(&mut one.url, new.clone()));
    }

    /// Puts all the `steps` in `all`, and gives those that moved.
    fn all_moved(all: &mut Vec<Self>, steps: &[Step]) -> Vec<Self> {
        for step in steps {
            Self::moved(all, step);
        }
        all.iter().filter(|one| steps.iter().any(|(_, new)| *new == one.url)).cloned().collect()
    }

    fn members(&self) -> [(&'static str, Value); 2] {
        let before: Vec<Value> = self.before.iter().map(|url| Value::from(url.as_str())).collect();
        [("url", Value::from(self.url.as_str())), ("before", Value::from(before))]
    }
}

impl Message {
    /// The message as the browser reads it.
    #[must_use]
    pub fn text(&self) -> String {
        let (kind, more) = match self {
            Self::Ready(build) => ("ready", vec![("build", build.map_or(Value::Null, Value::from))]),
            Self::Building => ("building", Vec::new()),
            Self::Error(diagnostics) => ("error", vec![("diagnostics", Value::from(diagnostics.clone()))]),
            Self::Reload => ("reload", Vec::new()),
            Self::Css(address) => ("css", address.members().to_vec()),
            Self::Islands(all) => {
                let all: Vec<Value> = all.iter().map(|one| Object::from_iter(one.members()).into()).collect();
                ("hmr", vec![("islands", Value::from(all))])
            }
        };
        let members = [("type", Value::from(kind))].into_iter().chain(more);
        // The numbers of a diagnostic are finite, so the text is always there.
        to_string(&Value::from(Object::from_iter(members))).unwrap_or_default()
    }
}

/// A page.
struct Page {
    number: u64,
    protocol: Conn,
    stream: UnixStream,
}

impl Page {
    /// Writes what the protocol has; whether the page goes on.
    fn flush(&mut self) -> bool {
        let output = self.protocol.take_output();
        self.stream.write_all(&output).is_ok() && !self.protocol.is_closed()
    }

    fn send(&mut self, text: &str) -> bool {
        self.protocol.send_text(text).is_ok() && self.flush()
    }
}

#[derive(Default)]
struct State {
    /// The build that the pages are of.
    build: Option<u32>,
    /// The style sheets that changed since that build.
    styles: Vec<Address>,
    /// The islands whose code did.
    islands: Vec<Address>,
    /// What the last build failed with.
    failure: Option<String>,
    /// The next number of a page.
    next: u64,
    pages: Vec<Page>,
}

impl State {
    fn broadcast(&mut self, text: &str) {
        self.pages.retain_mut(|page| {
            let goes_on = page.send(text);
            if !goes_on {
                // Its thread stops reading.
                let _ = page.stream.shutdown(Shutdown::Both);
            }
            goes_on
        });
    }
}

/// The pages that are open and what they have to know.
pub struct Hub {
    state: Arc<Mutex<State>>,
    /// Whether the pages load the program again when it changes.
    reloads: bool,
}

fn locked(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Hub {
    /// Answers on the socket `path`.
    ///
    /// # Errors
    ///
    /// The error of the socket or of the thread that serves it.
    pub fn new(path: &Path, reloads: bool) -> io::Result<Self> {
        let listener = UnixListener::bind(path)?;
        let hub = Self { state: Arc::default(), reloads };
        let state = Arc::clone(&hub.state);
        thread::Builder::new().name("rt-dev-hub".to_owned()).spawn(move || {
            for stream in listener.incoming().flatten() {
                let state = Arc::clone(&state);
                // A page without a thread connects again.
                let _ = thread::Builder::new().spawn(move || serve(&state, &stream, reloads));
            }
        })?;
        Ok(hub)
    }

    /// A build starts.
    pub fn building(&self) {
        locked(&self.state).broadcast(&Message::Building.text());
    }

    /// The build failed, and what served before goes on.
    pub fn failed(&self, diagnostics: Vec<Value>) {
        let text = Message::Error(diagnostics).text();
        let mut state = locked(&self.state);
        state.broadcast(&text);
        state.failure = Some(text);
    }

    /// The build is right, and the program is the one that serves.
    pub fn unchanged(&self) {
        let mut state = locked(&self.state);
        state.failure = None;
        let ready = ready(&state, self.reloads);
        state.broadcast(&ready);
    }

    /// The process of the build `build` serves.
    pub fn serves(&self, build: u32) {
        let mut state = locked(&self.state);
        state.failure = None;
        state.build = Some(build);
        state.styles.clear();
        state.islands.clear();
        let text = if self.reloads { Message::Reload.text() } else { ready(&state, false) };
        state.broadcast(&text);
    }

    /// Another process serves the same pages, and only what is in `moved` is another thing.
    pub fn changes(&self, moved: &Moved) {
        let mut state = locked(&self.state);
        state.failure = None;
        let styles = Address::all_moved(&mut state.styles, &moved.styles);
        let islands = Address::all_moved(&mut state.islands, &moved.islands);
        let ready = ready(&state, self.reloads);
        state.broadcast(&ready);
        if self.reloads {
            told(styles, islands).for_each(|text| state.broadcast(&text));
        }
    }

    /// How many pages are open.
    #[must_use]
    pub fn pages(&self) -> usize {
        locked(&self.state).pages.len()
    }
}

/// The messages of the style sheets and of the islands that changed.
fn told(styles: Vec<Address>, islands: Vec<Address>) -> impl Iterator<Item = String> {
    let islands = (!islands.is_empty()).then_some(Message::Islands(islands));
    styles.into_iter().map(Message::Css).chain(islands).map(|message| message.text())
}

fn ready(state: &State, reloads: bool) -> String {
    Message::Ready(state.build.filter(|_| reloads)).text()
}

/// Serves a connection of the program: one that only waits for the end of `rt dev`, or a WebSocket.
fn serve(state: &Mutex<State>, stream: &UnixStream, reloads: bool) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.by_ref().take(LINE).read_line(&mut line).is_err() {
        return;
    }
    if line == CONTROL_LINE {
        // The program sends no more, and ends the connection when it ends.
        let _ = io::copy(&mut reader, &mut io::sink());
    } else if line == SOCKET_LINE
        && let Some(number) = open(state, stream, reloads)
    {
        read(state, number, reader);
        locked(state).pages.retain(|page| page.number != number);
    }
}

/// Adds a page and tells it what there is.
fn open(state: &Mutex<State>, stream: &UnixStream, reloads: bool) -> Option<u64> {
    stream.set_write_timeout(Some(PATIENCE)).ok()?;
    let settings = Settings { side: Side::Server, compress: false, max_message: MAX_MESSAGE };
    let mut state = locked(state);
    state.next += 1;
    let mut page = Page { number: state.next, protocol: Conn::new(settings), stream: stream.try_clone().ok()? };
    // The page may have come before the last change.
    let changed = reloads.then(|| told(state.styles.clone(), state.islands.clone()));
    let texts = [ready(&state, reloads)].into_iter().chain(changed.into_iter().flatten()).chain(state.failure.clone());
    let is_open = texts.into_iter().all(|text| page.send(&text));
    let number = page.number;
    is_open.then(|| state.pages.push(page)).map(|()| number)
}

/// Reads what a page sends until one of the sides ends.
fn read(state: &Mutex<State>, number: u64, mut reader: BufReader<&UnixStream>) {
    let mut buffer = [0; BUFFER];
    loop {
        let Ok(length @ 1..) = reader.read(&mut buffer) else { return };
        let mut state = locked(state);
        let Some(page) = state.pages.iter_mut().find(|page| page.number == number) else { return };
        let events = page.protocol.feed(&buffer[..length]);
        let has_ended = events.iter().any(|event| matches!(event, Event::Close { .. }));
        if !page.flush() || has_ended {
            return;
        }
    }
}
