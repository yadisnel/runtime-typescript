//! The watch of a path with the inotify of the engine (FR-005). [`crate::watch`] decides what each event means.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::ffi::{OsStr, OsString};
use std::future::Future;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::task::Poll;
use std::time::Duration;

use rt_engine::engine::core::fsnotify::{Fsnotifier, FsnotifierEvent, FsnotifierFlags, FsnotifierWatch};
use rt_engine::engine::core::future::{ExceptionPtr, SystemError};
use rt_engine::engine::core::sleep::sleep_steady;
use rt_engine::engine::core::sstring::Sstring;

use crate::disk::blocking;
use crate::error::Error;
use crate::ops::{self, Kind, Walk};
use crate::watch::{Action, Answer, Event, Raw, Target, Watch, Watcher, mask};

/// How long the first half of a move waits for the other. The kernel writes them together.
const SETTLE: Duration = Duration::from_millis(10);
/// How many names a read of a folder takes at once.
const BATCH: usize = 256;
/// The errors of a folder that is gone, or that is another thing now: `ENOENT`, `ENOTDIR` and `ELOOP`.
const GONE: [i32; 3] = [2, 20, 40];
/// Watches the path only when it is a folder, and not through a link.
const NO_FOLLOW: FsnotifierFlags = FsnotifierFlags::from_bits(0x0200_0000);

type Read = Pin<Box<dyn Future<Output = Result<Vec<FsnotifierEvent>, ExceptionPtr>>>>;

/// The events of a path. Dropping it ends the watch.
pub struct Watching {
    path: PathBuf,
    logic: Watcher,
    notifier: Fsnotifier,
    watches: HashMap<Watch, FsnotifierWatch>,
    /// The read of the kernel's events, which goes on when the wait for the other half of a move ends first.
    read: Option<Read>,
    ready: VecDeque<Event>,
}

impl Drop for Watching {
    fn drop(&mut self) {
        // The read holds the descriptor until something wakes it.
        self.notifier.shutdown();
    }
}

impl Watching {
    /// Starts to watch a file, or a folder with those inside it when `recursive`.
    ///
    /// # Errors
    ///
    /// The error of the system, as `ENOENT`, or `ENOSPC` when the user has no watches left.
    pub async fn start(path: PathBuf, recursive: bool) -> Result<Self, Error> {
        let name = path.clone();
        let info = blocking(&path, move || ops::stat(&name)).await?;
        let target =
            if info.kind == Kind::Folder { Target::Folder { recursive } } else { Target::File { exists: true } };
        let notifier = Fsnotifier::new().map_err(|e| failure("inotify_init1", &path, &e))?;
        let logic = Watcher::new(path.clone(), target);
        let (watches, ready) = (HashMap::new(), VecDeque::new());
        let mut watching = Watching { path, logic, notifier, watches, read: None, ready };
        watching.watch_all(recursive && info.kind == Kind::Folder).await?;
        Ok(watching)
    }

    /// The next event, or nothing once what was watched is gone.
    ///
    /// # Errors
    ///
    /// The error of the system, as `ENOSPC` when a new folder cannot be watched. The watch of the others goes on.
    pub async fn next(&mut self) -> Option<Result<Event, Error>> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Some(Ok(event));
            }
            if self.logic.ended() {
                return None;
            }
            if let Err(e) = self.more().await {
                return Some(Err(e));
            }
        }
    }

    /// Takes the next events of the kernel.
    async fn more(&mut self) -> Result<(), Error> {
        let answer = match self.wait().await {
            Some(events) => {
                let events = events.map_err(|e| failure("read", &self.path, &e))?;
                self.logic.batch(&events.iter().map(raw).collect::<Vec<_>>())
            }
            None => self.logic.settle(),
        };
        self.act(answer).await
    }

    /// The result of the read, or nothing when the other half of a move does not come.
    async fn wait(&mut self) -> Option<Result<Vec<FsnotifierEvent>, ExceptionPtr>> {
        let notifier = &self.notifier;
        let read = self.read.get_or_insert_with(|| Box::pin(notifier.wait().into_future()));
        let mut limit = self.logic.is_waiting().then(|| Box::pin(sleep_steady(SETTLE).into_future()));
        let done = std::future::poll_fn(|context| {
            if let Poll::Ready(events) = read.as_mut().poll(context) {
                return Poll::Ready(Some(events));
            }
            match limit.as_mut().map(|limit| limit.as_mut().poll(context)) {
                Some(Poll::Ready(_)) => Poll::Ready(None),
                _ => Poll::Pending,
            }
        })
        .await;
        if done.is_some() {
            self.read = None;
        }
        done
    }

    /// Does what the logic asks for.
    async fn act(&mut self, answer: Answer) -> Result<(), Error> {
        let mut answers = VecDeque::from([answer]);
        while let Some(answer) = answers.pop_front() {
            self.ready.extend(answer.events);
            for action in answer.actions {
                match action {
                    Action::Forget(watch) => drop(self.watches.remove(&watch)),
                    Action::Rescan => self.watch_all(true).await?,
                    Action::Watch(path) => {
                        let Some(watch) = self.watch(&path, false).await? else { continue };
                        let entries = self.list(&path).await?;
                        answers.push_back(self.logic.appeared(&path, watch, entries));
                    }
                }
            }
        }
        Ok(())
    }

    /// Watches the root, and every folder inside it when `recursive`.
    async fn watch_all(&mut self, recursive: bool) -> Result<(), Error> {
        let mut folders = vec![self.logic.root().to_path_buf()];
        let mut first = true;
        while let Some(folder) = folders.pop() {
            // The watch goes before the list, so that a folder made after the list has its event.
            let watch = self.watch(&folder, first).await?;
            first = false;
            let Some(watch) = watch else { continue };
            self.logic.watched(folder.clone(), watch);
            if recursive {
                let entries = self.list(&folder).await?;
                folders
                    .extend(entries.into_iter().filter(|(_, is_folder)| *is_folder).map(|(name, _)| folder.join(name)));
            }
        }
        Ok(())
    }

    /// Watches one folder. One that is gone gives nothing, unless it is the root.
    async fn watch(&mut self, path: &Path, root: bool) -> Result<Option<Watch>, Error> {
        let events = FsnotifierFlags::from_bits(mask::ALL) | FsnotifierFlags::ONLYDIR;
        let events = if root { events } else { events | NO_FOLLOW };
        let name = Sstring::from_bytes(path.as_os_str().as_bytes());
        match self.notifier.create_watch(&name, events).await {
            Ok(mut watch) => {
                let token = watch.token();
                // The kernel gives the same number to the same folder, and dropping either watch would end it.
                match self.watches.entry(token) {
                    Entry::Occupied(_) => {
                        watch.release();
                    }
                    Entry::Vacant(place) => {
                        place.insert(watch);
                    }
                }
                Ok(Some(token))
            }
            Err(e) if !root && GONE.contains(&errno(&e)) => Ok(None),
            Err(e) => Err(failure("inotify_add_watch", path, &e)),
        }
    }

    /// The names of a folder and whether each is a folder. One that is gone has none.
    async fn list(&self, folder: &Path) -> Result<Vec<(OsString, bool)>, Error> {
        let path = folder.to_path_buf();
        let listed = blocking(folder, move || {
            let mut walk = Walk::new(&path, false)?;
            let mut names = Vec::new();
            loop {
                let batch = walk.next_batch(BATCH)?;
                if batch.is_empty() {
                    return Ok(names);
                }
                let name = |path: &Path| path.file_name().map(OsStr::to_os_string).unwrap_or_default();
                names.extend(batch.iter().map(|entry| (name(&entry.path), entry.kind == Kind::Folder)));
            }
        });
        match listed.await {
            Err(Error::System(e)) if GONE.contains(&e.errno) => Ok(Vec::new()),
            listed => listed,
        }
    }
}

fn raw(event: &FsnotifierEvent) -> Raw {
    let name = OsStr::from_bytes(event.name.as_bytes()).to_os_string();
    Raw { watch: event.id, mask: event.mask.bits(), cookie: event.seq, name }
}

fn errno(error: &ExceptionPtr) -> i32 {
    error.downcast_ref::<SystemError>().map_or(0, SystemError::code)
}

fn failure(syscall: &'static str, path: &Path, error: &ExceptionPtr) -> Error {
    Error::system(errno(error), syscall, path)
}
