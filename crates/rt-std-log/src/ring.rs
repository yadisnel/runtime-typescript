//! The buffer of a core (FR-002): one thread puts entries in and another one takes them out, without a lock.
//!
//! The memory is a ring of words. An entry is a word with its length and then its bytes, in whole words. `written` and
//! `read` count the words from the start of the program, so the ring is empty when they are the same.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

const WORD: usize = size_of::<u64>();

/// Keeps what a core writes and what the flusher writes in different cache lines, also on processors with 128 bytes.
#[derive(Debug, Default)]
#[repr(align(128))]
struct Padded(AtomicUsize);

#[derive(Debug)]
struct Shared {
    words: Box<[AtomicU64]>,
    written: Padded,
    read: Padded,
    dropped: AtomicU64,
}

impl Shared {
    fn word(&self, at: usize) -> &AtomicU64 {
        &self.words[at % self.words.len()]
    }
}

/// The bits of the word of an entry that have its length; the others say its stream.
const LENGTH_BITS: u32 = 56;

/// Where an entry goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stream {
    /// The output of the log.
    #[default]
    Log,
    /// The standard output of the process, for `console`.
    Stdout,
    /// Its standard error.
    Stderr,
}

impl Stream {
    const ALL: [Self; 3] = [Self::Log, Self::Stdout, Self::Stderr];

    /// The stream of the word of an entry.
    fn of(word: u64) -> Self {
        Self::ALL.into_iter().find(|&stream| stream as u64 == word >> LENGTH_BITS).unwrap_or_default()
    }
}

/// Entries taken out of the buffers.
#[derive(Debug, Default)]
pub struct Batch {
    /// Their bytes, one after the other.
    pub bytes: Vec<u8>,
    /// Where each one ends.
    pub ends: Vec<usize>,
    /// Where each one goes.
    pub streams: Vec<Stream>,
}

impl Batch {
    /// Forgets the entries and keeps the memory.
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.ends.clear();
        self.streams.clear();
    }
}

/// The side of the core.
#[derive(Debug)]
pub struct Producer {
    shared: Arc<Shared>,
    /// What the other side had read when this one last looked.
    read: usize,
}

/// The side of the flusher.
#[derive(Debug)]
pub struct Consumer {
    shared: Arc<Shared>,
}

/// A buffer of `bytes` bytes.
#[must_use]
pub fn ring(bytes: usize) -> (Producer, Consumer) {
    let words = std::iter::repeat_with(AtomicU64::default).take(bytes.div_ceil(WORD).max(2)).collect();
    let shared =
        Arc::new(Shared { words, written: Padded::default(), read: Padded::default(), dropped: AtomicU64::new(0) });
    (Producer { shared: Arc::clone(&shared), read: 0 }, Consumer { shared })
}

impl Producer {
    /// Puts an entry in the buffer. Without room for it, it is counted as dropped and `false` is given.
    pub fn push(&mut self, stream: Stream, entry: &[u8]) -> bool {
        let shared = &*self.shared;
        let start = shared.written.0.load(Ordering::Relaxed);
        let end = start + 1 + entry.len().div_ceil(WORD);
        if end - self.read > shared.words.len() {
            self.read = shared.read.0.load(Ordering::Acquire);
            if end - self.read > shared.words.len() {
                shared.dropped.fetch_add(1, Ordering::Relaxed);
                return false;
            }
        }
        shared.word(start).store((stream as u64) << LENGTH_BITS | entry.len() as u64, Ordering::Relaxed);
        let (whole, rest) = entry.as_chunks::<WORD>();
        for (at, chunk) in whole.iter().enumerate() {
            shared.word(start + 1 + at).store(u64::from_le_bytes(*chunk), Ordering::Relaxed);
        }
        if !rest.is_empty() {
            let mut last = [0; WORD];
            last[..rest.len()].copy_from_slice(rest);
            shared.word(end - 1).store(u64::from_le_bytes(last), Ordering::Relaxed);
        }
        // In one order with the sleep of the flusher, which looks at this after it says that it sleeps.
        shared.written.0.store(end, Ordering::SeqCst);
        true
    }
}

impl Consumer {
    /// Whether there is no entry.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.shared.written.0.load(Ordering::SeqCst) == self.shared.read.0.load(Ordering::Relaxed)
    }

    /// How many entries were dropped.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.shared.dropped.load(Ordering::Relaxed)
    }

    /// Moves to `batch` the entries that there are now.
    pub fn drain(&mut self, batch: &mut Batch) {
        let shared = &*self.shared;
        let end = shared.written.0.load(Ordering::Acquire);
        let mut at = shared.read.0.load(Ordering::Relaxed);
        while at < end {
            let head = shared.word(at).load(Ordering::Relaxed);
            // The length was a `usize` of this process.
            let length = usize::try_from(head & ((1 << LENGTH_BITS) - 1)).unwrap_or(0);
            let words = length.div_ceil(WORD);
            let stop = batch.bytes.len() + length;
            for word in at + 1..=at + words {
                batch.bytes.extend_from_slice(&shared.word(word).load(Ordering::Relaxed).to_le_bytes());
            }
            batch.bytes.truncate(stop);
            batch.ends.push(stop);
            batch.streams.push(Stream::of(head));
            at += 1 + words;
        }
        shared.read.0.store(end, Ordering::Release);
    }
}
