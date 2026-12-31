//! The thread that writes the entries of every core. It sleeps while there are none, and it writes at most once
//! in each [`PAUSE`], so many entries go in one write.

use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle, Thread};
use std::time::Duration;

use crate::output::Output;
use crate::ring::{Batch, Consumer, Producer, Stream, ring};

/// The time between two writes.
pub const PAUSE: Duration = Duration::from_millis(10);
/// The bytes of the buffer of a core, unless the program says others.
pub const BUFFER: usize = 4 << 20;

#[derive(Debug)]
struct State {
    buffers: Vec<Consumer>,
    output: Output,
    /// How many flushes were asked for, and how many of them are done.
    asked: u64,
    done: u64,
    is_ending: bool,
    /// Whether [`Flusher::end_with`] wrote the last entry.
    is_over: bool,
    /// Why the output did not take the first of the entries that it lost.
    failure: Option<String>,
}

#[derive(Debug)]
struct Shared {
    /// Taken while the thread writes, which lasts what the output needs: a core never waits for it.
    state: Mutex<State>,
    /// The buffers that the thread does not know yet.
    joining: Mutex<Vec<Consumer>>,
    flushed: Condvar,
    /// Whether the thread waits until somebody wakes it.
    is_asleep: AtomicBool,
    /// The entries lost because the output did not take them.
    failed: AtomicU64,
    /// Those lost because the buffer of their core was full.
    dropped: AtomicU64,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn joining(&self) -> MutexGuard<'_, Vec<Consumer>> {
        self.joining.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The thread, which ends when this is dropped, once it has written what there is.
#[derive(Debug)]
pub struct Flusher {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

/// The buffer of a core, whose entries the thread writes.
#[derive(Debug)]
pub struct CoreLog {
    producer: Producer,
    shared: Arc<Shared>,
    thread: Thread,
}

impl CoreLog {
    /// Gives an entry to the thread. `false` when the buffer is full: then the entry is dropped and counted.
    pub fn write(&mut self, entry: &[u8]) -> bool {
        self.write_to(Stream::Log, entry)
    }

    /// The same for an entry of a stream.
    pub fn write_to(&mut self, stream: Stream, entry: &[u8]) -> bool {
        let is_taken = self.producer.push(stream, entry);
        if !is_taken {
            self.shared.dropped.fetch_add(1, Ordering::Relaxed);
        }
        if self.shared.is_asleep.load(Ordering::SeqCst) && self.shared.is_asleep.swap(false, Ordering::SeqCst) {
            self.thread.unpark();
        }
        is_taken
    }
}

impl Flusher {
    /// Starts the thread, which writes to `output`.
    ///
    /// # Errors
    ///
    /// When the system gives no thread.
    pub fn start(output: Output) -> io::Result<Self> {
        let state =
            State { buffers: Vec::new(), output, asked: 0, done: 0, is_ending: false, is_over: false, failure: None };
        let shared = Arc::new(Shared {
            state: Mutex::new(state),
            joining: Mutex::default(),
            flushed: Condvar::new(),
            is_asleep: AtomicBool::new(false),
            failed: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
        });
        let of_thread = Arc::clone(&shared);
        let thread = thread::Builder::new().name("rt-log".to_owned()).spawn(move || run(&of_thread))?;
        Ok(Self { shared, thread: Some(thread) })
    }

    /// A buffer of `bytes` bytes for a core.
    ///
    /// # Panics
    ///
    /// Never: the thread is there until this is dropped.
    #[must_use]
    pub fn core(&self, bytes: usize) -> CoreLog {
        let (producer, consumer) = ring(bytes);
        self.shared.joining().push(consumer);
        let thread = self.thread.as_ref().expect("the thread of the logs").thread().clone();
        CoreLog { producer, shared: Arc::clone(&self.shared), thread }
    }

    /// Writes the entries of now to the output they were for, and the next ones to `output`.
    pub fn set_output(&self, output: Output) {
        self.flush();
        self.shared.state().output = output;
    }

    /// Returns when every entry of now is written.
    pub fn flush(&self) {
        let mut state = self.shared.state();
        state.asked += 1;
        let asked = state.asked;
        self.wake();
        while state.done < asked && !state.is_over {
            state = self.shared.flushed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Writes the entries of now of every core and then `entry`, which is the last one: nothing goes after it.
    pub fn end_with(&self, entry: &[u8]) {
        let mut state = self.shared.state();
        if state.is_over {
            return;
        }
        write_all(&self.shared, &mut state, &mut Batch::default());
        // The process ends, so nobody is told that the output did not take it.
        let _ = state.output.write_to(Stream::Log, entry);
        state.is_over = true;
        self.shared.flushed.notify_all();
        drop(state);
        self.wake();
    }

    /// How many entries were dropped because the buffer of their core was full.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.shared.dropped.load(Ordering::Relaxed)
    }

    /// How many entries were lost because the output did not take them.
    #[must_use]
    pub fn failed(&self) -> u64 {
        self.shared.failed.load(Ordering::Relaxed)
    }

    /// Why the output did not take the first of the entries that it lost.
    #[must_use]
    pub fn failure(&self) -> Option<String> {
        self.shared.state().failure.clone()
    }

    fn wake(&self) {
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }
}

impl Drop for Flusher {
    fn drop(&mut self) {
        self.shared.state().is_ending = true;
        self.wake();
        if let Some(thread) = self.thread.take() {
            // A panic of the thread was already reported.
            let _ = thread.join();
        }
    }
}

fn run(shared: &Shared) {
    let mut batch = Batch::default();
    loop {
        let (is_ending, is_idle) = turn(shared, &mut batch);
        if is_ending {
            return;
        }
        if is_idle {
            sleep(shared);
        } else {
            thread::park_timeout(PAUSE);
        }
    }
}

/// Writes what the buffers have. Gives whether the thread ends and whether there was nothing.
fn turn(shared: &Shared, batch: &mut Batch) -> (bool, bool) {
    let mut state = shared.state();
    if state.is_over {
        return (true, true);
    }
    let is_idle = write_all(shared, &mut state, batch);
    if state.done < state.asked {
        state.done = state.asked;
        shared.flushed.notify_all();
    }
    (state.is_ending, is_idle)
}

/// Writes what the buffers have, with the memory of `batch`. Gives whether there was nothing.
fn write_all(shared: &Shared, state: &mut State, batch: &mut Batch) -> bool {
    batch.clear();
    state.buffers.append(&mut shared.joining());
    for buffer in &mut state.buffers {
        buffer.drain(batch);
    }
    if batch.ends.is_empty() {
        return true;
    }
    let (lost, error) = state.output.write(batch);
    shared.failed.fetch_add(lost, Ordering::Relaxed);
    if state.failure.is_none() {
        state.failure = error.map(|error| error.to_string());
    }
    false
}

/// Sleeps until a core or a flush wakes the thread, unless something came before it said that it sleeps.
fn sleep(shared: &Shared) {
    shared.is_asleep.store(true, Ordering::SeqCst);
    let mut state = shared.state();
    state.buffers.append(&mut shared.joining());
    let has_work = state.is_ending || state.done < state.asked || state.buffers.iter().any(|buffer| !buffer.is_empty());
    drop(state);
    if !has_work {
        thread::park();
    }
    shared.is_asleep.store(false, Ordering::SeqCst);
}
