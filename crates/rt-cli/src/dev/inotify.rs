//! The signals of the kernel when something changes in some folders.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::PathBuf;
use std::sync::mpsc::Sender;

use rt_runtime::inotify::{Inotify, mask};

use crate::watch::folders_within;

/// What tells that a file or a folder changed. A file is changed once whoever writes it closes it.
const CHANGES: u32 = mask::CLOSE_WRITE | mask::CREATE | mask::DELETE | mask::MOVED_FROM | mask::MOVED_TO | mask::ATTRIB;
/// The bytes of the events of one read. Only that there are some matters.
const EVENTS: usize = 16 << 10;

/// Sends a signal after each change inside `folders`, until nobody receives them.
///
/// # Errors
///
/// What the kernel refuses: too many watches, or a folder that is gone.
pub fn follow(folders: &[PathBuf], sender: &Sender<()>) -> io::Result<()> {
    let inotify = Inotify::new()?;
    let watch = || -> io::Result<()> {
        for folder in folders_within(folders) {
            match inotify.add(&folder, CHANGES) {
                // It went away after it was listed, which has its own event.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                other => other?,
            }
        }
        Ok(())
    };
    watch()?;
    // What changed before the watches has no event.
    let _ = sender.send(());
    let mut events = File::from(inotify.try_clone()?);
    let mut buffer = vec![0; EVENTS];
    loop {
        if events.read(&mut buffer)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        // A new folder may have files already. To watch again one that is watched changes nothing.
        watch()?;
        if sender.send(()).is_err() {
            return Ok(());
        }
    }
}
