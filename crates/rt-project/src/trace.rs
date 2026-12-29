//! What a build asked about the files and what it was told (018 FR-010). Asked again, the same answers mean that the
//! build would do the same: a file that appears where an import looked for it changes one of them.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Mutex, PoisonError};

use rtc_resolve::provider::{Entry, SourceProvider};

/// What is asked about a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Question {
    /// Its bytes.
    Read,
    /// The names in it.
    Entries,
    /// Where it is, after links.
    RealPath,
}

const QUESTIONS: [Question; 3] = [Question::Read, Question::Entries, Question::RealPath];
const HASH: usize = 32;

/// The questions of a build, each with the hash of its answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trace(BTreeMap<(Question, String), [u8; HASH]>);

/// Files that remember what they were asked.
pub struct Traced<'a> {
    files: &'a (dyn SourceProvider + Sync),
    /// The paths that the build itself writes: a folder that holds one of them is listed without it.
    written: &'a [String],
    asked: Mutex<Trace>,
}

impl fmt::Debug for Traced<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Traced").finish_non_exhaustive()
    }
}

impl<'a> Traced<'a> {
    /// The files `files`, for a build that writes the paths `written`.
    #[must_use]
    pub fn new(files: &'a (dyn SourceProvider + Sync), written: &'a [String]) -> Self {
        Self { files, written, asked: Mutex::default() }
    }

    /// Everything that was asked.
    #[must_use]
    pub fn finish(self) -> Trace {
        self.asked.into_inner().unwrap_or_else(PoisonError::into_inner)
    }

    fn answered<T>(
        &self,
        question: Question,
        path: &str,
        answer: Option<T>,
        hash: fn(&Self, &str, &T) -> Hash,
    ) -> Option<T> {
        let hashed = answer.as_ref().map_or([0; HASH], |answer| hash(self, path, answer));
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.0.insert((question, path.to_owned()), hashed);
        answer
    }

    fn of_entries(&self, dir: &str, entries: &[Entry]) -> Hash {
        let is_own = |entry: &Entry| self.written.iter().any(|path| is_in(path, dir, &entry.name));
        let mut text = Vec::new();
        for entry in entries.iter().filter(|entry| !is_own(entry)) {
            text.extend_from_slice(entry.name.as_bytes());
            // No name has a `/`.
            text.extend_from_slice(if entry.dir { b"//" } else { b"/" });
        }
        rt_blake3::hash(&text)
    }
}

type Hash = [u8; HASH];

/// Whether `path` is the entry `name` of the folder `dir`.
fn is_in(path: &str, dir: &str, name: &str) -> bool {
    path.strip_suffix(name).and_then(|parent| parent.strip_suffix('/')).is_some_and(|parent| parent == dir)
}

impl SourceProvider for Traced<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.answered(Question::Read, path, self.files.read(path), |_, _, bytes| rt_blake3::hash(bytes))
    }

    fn entries(&self, dir: &str) -> Option<Vec<Entry>> {
        self.answered(Question::Entries, dir, self.files.entries(dir), |traced, dir, entries| {
            traced.of_entries(dir, entries)
        })
    }

    fn real_path(&self, path: &str) -> Option<String> {
        let real = self.files.real_path(path);
        self.answered(Question::RealPath, path, real, |_, _, path| rt_blake3::hash(path.as_bytes()))
    }
}

impl Trace {
    /// Whether `files` answer every question as they did, for a build that writes the paths `written`.
    #[must_use]
    pub fn holds(&self, files: &(dyn SourceProvider + Sync), written: &[String]) -> bool {
        self.0.iter().all(|((question, path), answer)| {
            let now = Traced::new(files, written);
            match question {
                Question::Read => drop(now.read(path)),
                Question::Entries => drop(now.entries(path)),
                Question::RealPath => drop(now.real_path(path)),
            }
            now.finish().0.values().eq([answer])
        })
    }

    /// The trace as bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        self.0.iter().fold(Vec::new(), |mut bytes, ((question, path), answer)| {
            bytes.push(*question as u8);
            bytes.extend_from_slice(answer);
            bytes.extend_from_slice(path.as_bytes());
            bytes.push(0);
            bytes
        })
    }

    /// The trace that [`encode`](Self::encode) wrote; nothing for other bytes.
    #[must_use]
    pub fn decode(mut bytes: &[u8]) -> Option<Self> {
        let mut all = BTreeMap::new();
        while let Some((question, rest)) = bytes.split_first() {
            let question = *QUESTIONS.get(usize::from(*question))?;
            let (answer, rest) = rest.split_first_chunk::<HASH>()?;
            let end = rest.iter().position(|byte| *byte == 0)?;
            all.insert((question, String::from_utf8(rest[..end].to_vec()).ok()?), *answer);
            bytes = &rest[end + 1..];
        }
        Some(Self(all))
    }
}
