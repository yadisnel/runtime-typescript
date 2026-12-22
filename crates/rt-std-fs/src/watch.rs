//! What the events of inotify mean for the program (FR-005), without system calls.
//!
//! The caller owns the descriptor. It gives [`Watcher::batch`] the events of each read and does the [`Action`]s of the
//! answer. A folder that appears in a recursive watch is watched too. What it already had when its watch started has no
//! event, so the caller lists it and [`Watcher::appeared`] reports it.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The bits of inotify that the watcher uses.
pub mod mask {
    /// The content of a file changed.
    pub const MODIFY: u32 = 0x2;
    /// A name left the folder.
    pub const MOVED_FROM: u32 = 0x40;
    /// A name came to the folder.
    pub const MOVED_TO: u32 = 0x80;
    /// A name was made in the folder.
    pub const CREATE: u32 = 0x100;
    /// A name was removed from the folder.
    pub const DELETE: u32 = 0x200;
    /// The folder itself was removed.
    pub const DELETE_SELF: u32 = 0x400;
    /// The folder itself has another path.
    pub const MOVE_SELF: u32 = 0x800;
    /// The file system of the folder is gone.
    pub const UNMOUNT: u32 = 0x2000;
    /// The kernel dropped events.
    pub const OVERFLOW: u32 = 0x4000;
    /// The kernel ended the watch.
    pub const IGNORED: u32 = 0x8000;
    /// The name is a folder.
    pub const FOLDER: u32 = 0x4000_0000;
    /// The events to ask the kernel for.
    pub const ALL: u32 = MODIFY | MOVED_FROM | MOVED_TO | CREATE | DELETE | DELETE_SELF | MOVE_SELF;
}

/// The number that the kernel gives to a watched folder.
pub type Watch = i32;

/// An event of the kernel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raw {
    /// The folder.
    pub watch: Watch,
    /// What happened, as bits of [`mask`].
    pub mask: u32,
    /// The same number in the two halves of a move.
    pub cookie: u32,
    /// The name in the folder, or nothing when the event is of the folder.
    pub name: OsString,
}

/// What an event tells the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A path appeared.
    Create,
    /// The content of a file changed.
    Modify,
    /// A path is gone.
    Remove,
    /// A path has another name inside what is watched.
    Rename,
    /// Changes came faster than they were read, and some were lost or cannot be told in order. The program has to look
    /// again.
    Overflow,
}

/// An event for the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// What happened.
    pub kind: Kind,
    /// The path, the new one in a rename and the watched one after an overflow.
    pub path: PathBuf,
    /// The path before a rename.
    pub from: Option<PathBuf>,
}

/// What the caller has to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Watch a folder, list it and call [`Watcher::appeared`]. One that is not there is left: its removal, or another
    /// action with its new path, is on its way.
    Watch(PathBuf),
    /// End the watch of a folder.
    Forget(Watch),
    /// Watch again every folder of the tree, with [`Watcher::watched`] for each.
    Rescan,
}

/// The answer to some events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// The events for the program, in order.
    pub events: Vec<Event>,
    /// What to do, in order.
    pub actions: Vec<Action>,
}

/// What is watched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A folder, with those inside it when `recursive`.
    Folder {
        /// Whether the folders inside are watched.
        recursive: bool,
    },
    /// A file. Its folder is what is watched, because a program that saves a file often replaces it with another.
    File {
        /// Whether the file is there.
        exists: bool,
    },
}

/// The first half of a move.
#[derive(Clone, Debug)]
struct Moved {
    cookie: u32,
    path: PathBuf,
    folder: bool,
}

/// The state of a watch.
#[derive(Debug)]
pub struct Watcher {
    path: PathBuf,
    target: Target,
    folders: BTreeMap<Watch, PathBuf>,
    /// The folders of [`Action::Watch`] whose watch has not started.
    unwatched: BTreeSet<PathBuf>,
    /// The paths that [`Watcher::appeared`] reported and whose event may still come.
    reported: BTreeSet<PathBuf>,
    moved: Option<Moved>,
    ended: bool,
}

impl Watcher {
    /// The watch of `path`. The caller watches the folder of [`Watcher::root`], and those inside it when the target is
    /// recursive, and calls [`Watcher::watched`] for each.
    #[must_use]
    pub fn new(path: PathBuf, target: Target) -> Self {
        Self {
            path,
            target,
            folders: BTreeMap::new(),
            unwatched: BTreeSet::new(),
            reported: BTreeSet::new(),
            moved: None,
            ended: false,
        }
    }

    /// The first folder to watch.
    #[must_use]
    pub fn root(&self) -> &Path {
        match self.target {
            Target::Folder { .. } => &self.path,
            Target::File { .. } => match self.path.parent() {
                Some(folder) if !folder.as_os_str().is_empty() => folder,
                _ => Path::new("."),
            },
        }
    }

    /// Whether what was watched is gone and no more events come.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Whether the last batch ended in the first half of a move. The caller waits a moment for the next batch and, without
    /// one, calls [`Watcher::settle`].
    #[must_use]
    pub fn is_waiting(&self) -> bool {
        self.moved.is_some()
    }

    /// Notes that the folder `path` has the watch `watch`.
    pub fn watched(&mut self, path: PathBuf, watch: Watch) {
        self.folders.insert(watch, path);
    }

    /// Notes the watch of a folder of [`Action::Watch`], and reports what it already had. Each entry is a name and whether it
    /// is a folder.
    pub fn appeared(&mut self, path: &Path, watch: Watch, entries: Vec<(OsString, bool)>) -> Answer {
        let mut answer = Answer::default();
        self.unwatched.remove(path);
        match self.folders.insert(watch, path.to_path_buf()) {
            None => {}
            Some(old) if old == path => return answer,
            Some(_) => {
                // It was moved, and the event of the move has not been read. The events before that one are of the old path,
                // and the list is of the new one.
                self.lost(&mut answer);
                return answer;
            }
        }
        for (name, folder) in entries {
            let entry = path.join(name);
            if self.reported.insert(entry.clone()) {
                self.created(entry, folder, &mut answer);
            }
        }
        answer
    }

    /// Reads the events of the kernel in their order.
    pub fn batch(&mut self, raws: &[Raw]) -> Answer {
        let mut answer = Answer::default();
        for raw in raws {
            if self.ended {
                break;
            }
            self.event(raw, &mut answer);
        }
        answer
    }

    /// Reports as removed the path of a move whose second half did not come.
    pub fn settle(&mut self) -> Answer {
        let mut answer = Answer::default();
        self.left(&mut answer);
        answer
    }

    fn event(&mut self, raw: &Raw, answer: &mut Answer) {
        let has = |bits| raw.mask & bits != 0;
        let second = has(mask::MOVED_TO) && self.moved.as_ref().is_some_and(|moved| moved.cookie == raw.cookie);
        if !second {
            self.left(answer);
        }
        if has(mask::OVERFLOW) {
            self.lost(answer);
            return;
        }
        let Some(folder) = self.folders.get(&raw.watch).cloned() else { return };
        if has(mask::IGNORED) {
            self.folders.remove(&raw.watch);
        }
        if raw.name.is_empty() {
            if has(mask::DELETE_SELF | mask::MOVE_SELF | mask::UNMOUNT | mask::IGNORED) && folder == self.root() {
                answer.events.push(Event { kind: Kind::Remove, path: self.path.clone(), from: None });
                self.ended = true;
            }
            return;
        }
        let path = folder.join(&raw.name);
        let is_folder = has(mask::FOLDER);
        if has(mask::MOVED_FROM) {
            self.moved = Some(Moved { cookie: raw.cookie, path, folder: is_folder });
        } else if has(mask::MOVED_TO) {
            match self.moved.take() {
                Some(moved) => self.renamed(moved, path, answer),
                None => self.arrived(path, is_folder, answer),
            }
        } else if has(mask::CREATE) {
            self.arrived(path, is_folder, answer);
        } else if has(mask::DELETE) {
            self.removed(path, answer);
        } else if has(mask::MODIFY) {
            self.modified(path, answer);
        }
    }

    /// Asks the program to look again, and the caller to watch every folder again.
    fn lost(&mut self, answer: &mut Answer) {
        self.reported.clear();
        self.unwatched.clear();
        answer.events.push(Event { kind: Kind::Overflow, path: self.path.clone(), from: None });
        answer.actions.push(Action::Rescan);
    }

    /// Whether the program asked for `path`.
    fn wanted(&self, path: &Path) -> bool {
        match self.target {
            Target::Folder { .. } => true,
            // The folder may be `.`, which the path of the program does not have.
            Target::File { .. } => path.file_name() == self.path.file_name(),
        }
    }

    /// A name came to its folder. One that was found in the list of the folder is known.
    fn arrived(&mut self, path: PathBuf, folder: bool, answer: &mut Answer) {
        if !self.reported.remove(&path) {
            self.created(path, folder, answer);
        }
    }

    fn created(&mut self, path: PathBuf, folder: bool, answer: &mut Answer) {
        if !self.wanted(&path) {
            return;
        }
        if let Target::File { exists } = &mut self.target {
            // Another file in the place of the one that was there.
            let kind = if std::mem::replace(exists, true) { Kind::Modify } else { Kind::Create };
            answer.events.push(Event { kind, path: self.path.clone(), from: None });
            return;
        }
        if folder && self.target == (Target::Folder { recursive: true }) {
            self.unwatched.insert(path.clone());
            answer.actions.push(Action::Watch(path.clone()));
        }
        answer.events.push(Event { kind: Kind::Create, path, from: None });
    }

    fn removed(&mut self, path: PathBuf, answer: &mut Answer) {
        for paths in [&mut self.reported, &mut self.unwatched] {
            paths.retain(|other| !other.starts_with(&path));
        }
        if !self.wanted(&path) {
            return;
        }
        if let Target::File { exists } = &mut self.target {
            *exists = false;
            answer.events.push(Event { kind: Kind::Remove, path: self.path.clone(), from: None });
        } else {
            answer.events.push(Event { kind: Kind::Remove, path, from: None });
        }
    }

    fn modified(&mut self, path: PathBuf, answer: &mut Answer) {
        if !self.wanted(&path) {
            return;
        }
        let path = if matches!(self.target, Target::File { .. }) { self.path.clone() } else { path };
        let event = Event { kind: Kind::Modify, path, from: None };
        // A program that writes a file in pieces gives an event for each.
        if answer.events.last() != Some(&event) {
            answer.events.push(event);
        }
    }

    fn renamed(&mut self, moved: Moved, to: PathBuf, answer: &mut Answer) {
        match (self.wanted(&moved.path), self.wanted(&to)) {
            (true, true) => {}
            (true, false) => return self.renamed_away(to, answer),
            (false, true) => return self.created(to, moved.folder, answer),
            (false, false) => return,
        }
        let from = moved.path;
        // The list of its folder already gave the new path, so the program has both.
        let known = self.reported.remove(&to);
        let place = |path: &Path| path.strip_prefix(&from).ok().map(|rest| join(&to, rest));
        for path in self.folders.values_mut() {
            if let Some(new) = place(path) {
                *path = new;
            }
        }
        for paths in [&mut self.reported, &mut self.unwatched] {
            *paths = std::mem::take(paths).into_iter().map(|path| place(&path).unwrap_or(path)).collect();
        }
        // The watches that did not find their folder at its old path.
        let again = self.unwatched.iter().filter(|path| path.starts_with(&to));
        answer.actions.extend(again.cloned().map(Action::Watch));
        answer.events.push(if known {
            Event { kind: Kind::Remove, path: from, from: None }
        } else {
            Event { kind: Kind::Rename, path: to, from: Some(from) }
        });
    }

    /// The watched file has another name.
    fn renamed_away(&mut self, to: PathBuf, answer: &mut Answer) {
        self.target = Target::File { exists: false };
        answer.events.push(Event { kind: Kind::Rename, path: to, from: Some(self.path.clone()) });
    }

    /// The path of the first half of a move went to a folder that is not watched.
    fn left(&mut self, answer: &mut Answer) {
        let Some(moved) = self.moved.take() else { return };
        let gone: Vec<Watch> = self
            .folders
            .iter()
            .filter(|(_, path)| moved.folder && path.starts_with(&moved.path))
            .map(|(watch, _)| *watch)
            .collect();
        for watch in gone {
            self.folders.remove(&watch);
            answer.actions.push(Action::Forget(watch));
        }
        self.removed(moved.path, answer);
    }
}

/// `path` joined with `rest`, without the slash that [`Path::join`] adds for an empty one.
fn join(path: &Path, rest: &Path) -> PathBuf {
    if rest.as_os_str().is_empty() { path.to_path_buf() } else { path.join(rest) }
}
