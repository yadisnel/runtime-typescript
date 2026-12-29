//! How `rt dev` knows that a file changed (041 FR-002): on Linux the kernel says it, and elsewhere the files are looked
//! at now and then. Either way, what changed is what two looks at the files tell.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

use crate::watch::Files;

/// How long the files have to be still: an editor writes one in several steps, and a tool writes several files.
pub const DEBOUNCE: Duration = Duration::from_millis(10);

/// The files of a project, as they were when they were last looked at.
#[derive(Debug)]
pub struct Changes {
    folders: Vec<PathBuf>,
    files: Files,
    signals: Receiver<()>,
}

/// Sends a signal when something may have changed, from a thread that ends with its receiver.
fn signals(folders: Vec<PathBuf>) -> Receiver<()> {
    let (sender, receiver) = channel();
    thread::spawn(move || {
        #[cfg(target_os = "linux")]
        match crate::dev::inotify::follow(&folders, &sender) {
            Ok(()) => return,
            Err(error) => eprintln!("warning: the kernel does not tell what changes, so rt looks: {error}"),
        }
        let mut before = Files::of_app(&folders);
        // What changed before this look is not told by the next ones.
        let _ = sender.send(());
        loop {
            thread::sleep(crate::watch::PERIOD);
            let now = Files::of_app(&folders);
            if now != before && sender.send(()).is_err() {
                return;
            }
            before = now;
        }
    });
    receiver
}

impl Changes {
    /// Looks at the files of `folders` and at what happens to them from now on.
    #[must_use]
    pub fn new(folders: Vec<PathBuf>) -> Self {
        let signals = signals(folders.clone());
        Self { files: Files::of_app(&folders), folders, signals }
    }

    /// The same for `folders`, which a manifest changes; the files are those that were seen.
    #[must_use]
    pub fn within(self, folders: Vec<PathBuf>) -> Self {
        if folders == self.folders { self } else { Self { files: self.files, ..Self::new(folders) } }
    }

    /// Waits up to `time` for a change, and gives the paths that changed since the last call, or none.
    pub fn wait(&mut self, time: Duration) -> Vec<PathBuf> {
        match self.signals.recv_timeout(time) {
            Ok(()) => while self.signals.recv_timeout(DEBOUNCE).is_ok() {},
            Err(RecvTimeoutError::Timeout) => return Vec::new(),
            // The thread of the signals never ends before this value does, except by a panic.
            Err(RecvTimeoutError::Disconnected) => thread::sleep(time),
        }
        self.look()
    }

    /// The paths that changed since the last look.
    pub fn look(&mut self) -> Vec<PathBuf> {
        let now = Files::of_app(&self.folders);
        let changed = now.changed_since(&self.files);
        self.files = now;
        changed
    }
}
