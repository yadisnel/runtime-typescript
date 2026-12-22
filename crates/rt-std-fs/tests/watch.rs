//! The logic of the watcher: each event on its own, and a model of a file system with its inotify.

mod common;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use common::Noise;
use rt_std_fs::watch::{Action, Answer, Event, Kind, Raw, Target, Watch, Watcher, mask};

const ROOT: Watch = 1;

fn raw(watch: Watch, mask: u32, cookie: u32, name: &str) -> Raw {
    Raw { watch, mask, cookie, name: name.into() }
}

fn event(kind: Kind, path: &str) -> Event {
    Event { kind, path: path.into(), from: None }
}

fn renamed(from: &str, to: &str) -> Event {
    Event { kind: Kind::Rename, path: to.into(), from: Some(from.into()) }
}

fn folder(recursive: bool) -> Watcher {
    let mut watcher = Watcher::new("/w".into(), Target::Folder { recursive });
    assert_eq!(watcher.root(), Path::new("/w"));
    watcher.watched("/w".into(), ROOT);
    watcher
}

fn file(exists: bool) -> Watcher {
    let mut watcher = Watcher::new("/w/a.txt".into(), Target::File { exists });
    assert_eq!(watcher.root(), Path::new("/w"));
    watcher.watched("/w".into(), ROOT);
    watcher
}

#[test]
fn a_folder_reports_its_names() {
    let mut watcher = folder(false);
    let answer = watcher.batch(&[
        raw(ROOT, mask::CREATE, 0, "a"),
        raw(ROOT, mask::MODIFY, 0, "a"),
        raw(ROOT, mask::MODIFY, 0, "a"),
        raw(ROOT, mask::MOVED_FROM, 7, "a"),
        raw(ROOT, mask::MOVED_TO, 7, "b"),
        raw(ROOT, mask::DELETE, 0, "b"),
        raw(ROOT, mask::CREATE | mask::FOLDER, 0, "c"),
        raw(99, mask::CREATE, 0, "of no watch"),
    ]);
    let expected = [
        event(Kind::Create, "/w/a"),
        event(Kind::Modify, "/w/a"),
        renamed("/w/a", "/w/b"),
        event(Kind::Remove, "/w/b"),
        event(Kind::Create, "/w/c"),
    ];
    assert_eq!(answer, Answer { events: expected.into(), actions: vec![] });
}

#[test]
fn a_move_with_one_half_is_a_create_or_a_remove() {
    let mut watcher = folder(false);
    let answer = watcher.batch(&[raw(ROOT, mask::MOVED_TO, 1, "in"), raw(ROOT, mask::MOVED_FROM, 2, "out")]);
    assert_eq!(answer.events, [event(Kind::Create, "/w/in")]);
    assert!(watcher.is_waiting());
    assert_eq!(watcher.settle().events, [event(Kind::Remove, "/w/out")]);
    assert!(!watcher.is_waiting());
    assert_eq!(watcher.settle(), Answer::default());
    let halves = [raw(ROOT, mask::MOVED_FROM, 3, "x"), raw(ROOT, mask::MOVED_TO, 4, "y")];
    assert_eq!(watcher.batch(&halves).events, [event(Kind::Remove, "/w/x"), event(Kind::Create, "/w/y")]);
    // The second half comes in the next read.
    assert_eq!(watcher.batch(&[raw(ROOT, mask::MOVED_FROM, 5, "m")]), Answer::default());
    assert_eq!(watcher.batch(&[raw(ROOT, mask::MOVED_TO, 5, "n")]).events, [renamed("/w/m", "/w/n")]);
}

#[test]
fn a_new_folder_is_watched_and_its_content_reported_once() {
    let mut watcher = folder(true);
    let answer = watcher.batch(&[raw(ROOT, mask::CREATE | mask::FOLDER, 0, "d")]);
    assert_eq!(answer.actions, [Action::Watch("/w/d".into())]);
    let answer = watcher.appeared(Path::new("/w/d"), 2, vec![("x".into(), false), ("e".into(), true)]);
    assert_eq!(answer.events, [event(Kind::Create, "/w/d/x"), event(Kind::Create, "/w/d/e")]);
    assert_eq!(answer.actions, [Action::Watch("/w/d/e".into())]);
    // Both came between the start of the watch and the list.
    let answer = watcher.batch(&[raw(2, mask::CREATE, 0, "x"), raw(2, mask::MOVED_TO | mask::FOLDER, 9, "e")]);
    assert_eq!(answer, Answer::default());
    // Removed and made again: this one is new.
    let answer = watcher.batch(&[raw(2, mask::DELETE, 0, "x"), raw(2, mask::CREATE, 0, "x")]);
    assert_eq!(answer.events, [event(Kind::Remove, "/w/d/x"), event(Kind::Create, "/w/d/x")]);
}

#[test]
fn a_renamed_folder_keeps_its_watches() {
    let mut watcher = folder(true);
    watcher.watched("/w/d".into(), 2);
    watcher.watched("/w/d/e".into(), 3);
    watcher.watched("/w/dd".into(), 4);
    let halves = [mask::MOVED_FROM, mask::MOVED_TO].map(|half| half | mask::FOLDER);
    let answer =
        watcher.batch(&[raw(ROOT, halves[0], 1, "d"), raw(ROOT, halves[1], 1, "n"), raw(2, mask::MOVE_SELF, 0, "")]);
    assert_eq!(answer.events, [renamed("/w/d", "/w/n")]);
    assert_eq!(answer.actions, []);
    assert_eq!(watcher.appeared(Path::new("/w/n"), 2, vec![("e".into(), true)]), Answer::default(), "it is known");
    let answer = watcher.batch(&[raw(3, mask::CREATE, 0, "x"), raw(4, mask::CREATE, 0, "y")]);
    assert_eq!(answer.events, [event(Kind::Create, "/w/n/e/x"), event(Kind::Create, "/w/dd/y")]);
    // Out of what is watched.
    watcher.batch(&[raw(ROOT, halves[0], 2, "n")]);
    let answer = watcher.settle();
    assert_eq!(answer.events, [event(Kind::Remove, "/w/n")]);
    assert_eq!(answer.actions, [Action::Forget(2), Action::Forget(3)]);
    assert_eq!(watcher.batch(&[raw(3, mask::CREATE, 0, "x"), raw(3, mask::IGNORED, 0, "")]), Answer::default());
}

#[test]
fn a_watch_that_did_not_find_its_folder_is_asked_for_again() {
    let mut watcher = folder(true);
    watcher.watched("/w/d".into(), 2);
    let answer = watcher.batch(&[raw(2, mask::CREATE | mask::FOLDER, 0, "e")]);
    assert_eq!(answer.actions, [Action::Watch("/w/d/e".into())]);
    let halves = [mask::MOVED_FROM, mask::MOVED_TO].map(|half| half | mask::FOLDER);
    let answer = watcher.batch(&[raw(ROOT, halves[0], 1, "d"), raw(ROOT, halves[1], 1, "n")]);
    assert_eq!(answer.actions, [Action::Watch("/w/n/e".into())]);
    watcher.appeared(Path::new("/w/n/e"), 3, vec![]);
    let answer = watcher.batch(&[raw(ROOT, halves[0], 2, "n"), raw(ROOT, halves[1], 2, "m")]);
    assert_eq!(answer.actions, []);
}

#[test]
fn a_rename_into_a_listed_folder_leaves_one_path() {
    let mut watcher = folder(true);
    watcher.batch(&[raw(ROOT, mask::CREATE, 0, "x"), raw(ROOT, mask::CREATE | mask::FOLDER, 0, "d")]);
    let answer = watcher.appeared(Path::new("/w/d"), 2, vec![("y".into(), false)]);
    assert_eq!(answer.events, [event(Kind::Create, "/w/d/y")]);
    let answer = watcher.batch(&[raw(ROOT, mask::MOVED_FROM, 1, "x"), raw(2, mask::MOVED_TO, 1, "y")]);
    assert_eq!(answer.events, [event(Kind::Remove, "/w/x")]);
}

#[test]
fn a_folder_found_in_another_place_makes_the_program_look_again() {
    let mut watcher = folder(true);
    watcher.watched("/w/a".into(), 2);
    watcher.batch(&[raw(ROOT, mask::CREATE | mask::FOLDER, 0, "d")]);
    watcher.appeared(Path::new("/w/d"), 3, vec![("a".into(), true)]);
    let answer = watcher.appeared(Path::new("/w/d/a"), 2, vec![("x".into(), false)]);
    assert_eq!(answer, Answer { events: vec![event(Kind::Overflow, "/w")], actions: vec![Action::Rescan] });
}

#[test]
fn a_file_is_followed_when_another_replaces_it() {
    let mut watcher = file(true);
    let answer = watcher.batch(&[
        raw(ROOT, mask::CREATE, 0, "other"),
        raw(ROOT, mask::MODIFY, 0, "other"),
        raw(ROOT, mask::DELETE, 0, "other"),
        raw(ROOT, mask::MOVED_FROM, 1, "other"),
        raw(ROOT, mask::MOVED_TO, 1, "another"),
        raw(ROOT, mask::MODIFY, 0, "a.txt"),
    ]);
    assert_eq!(answer.events, [event(Kind::Modify, "/w/a.txt")]);
    let replaced = [raw(ROOT, mask::MOVED_FROM, 2, "a.tmp"), raw(ROOT, mask::MOVED_TO, 2, "a.txt")];
    assert_eq!(watcher.batch(&replaced).events, [event(Kind::Modify, "/w/a.txt")]);
    let answer = watcher.batch(&[
        raw(ROOT, mask::DELETE, 0, "a.txt"),
        raw(ROOT, mask::CREATE, 0, "a.txt"),
        raw(ROOT, mask::MOVED_FROM, 3, "a.txt"),
        raw(ROOT, mask::MOVED_TO, 3, "b.txt"),
        raw(ROOT, mask::MOVED_TO, 4, "a.txt"),
    ]);
    let expected = [
        event(Kind::Remove, "/w/a.txt"),
        event(Kind::Create, "/w/a.txt"),
        renamed("/w/a.txt", "/w/b.txt"),
        event(Kind::Create, "/w/a.txt"),
    ];
    assert_eq!(answer, Answer { events: expected.into(), actions: vec![] });
    assert_eq!(file(false).batch(&[raw(ROOT, mask::CREATE, 0, "a.txt")]).events, [event(Kind::Create, "/w/a.txt")]);
}

#[test]
fn a_file_without_a_folder_is_in_the_current_one() {
    let mut watcher = Watcher::new("a.txt".into(), Target::File { exists: true });
    assert_eq!(watcher.root(), Path::new("."));
    watcher.watched(".".into(), ROOT);
    assert_eq!(watcher.batch(&[raw(ROOT, mask::MODIFY, 0, "a.txt")]).events, [event(Kind::Modify, "a.txt")]);
}

#[test]
fn the_watch_ends_with_its_folder() {
    for gone in [mask::DELETE_SELF, mask::MOVE_SELF, mask::UNMOUNT, mask::IGNORED] {
        let mut watcher = folder(true);
        watcher.watched("/w/d".into(), 2);
        assert_eq!(watcher.batch(&[raw(2, gone, 0, "")]), Answer::default(), "the folder above tells of this one");
        assert!(!watcher.ended());
        let answer =
            watcher.batch(&[raw(ROOT, gone, 0, ""), raw(ROOT, mask::IGNORED, 0, ""), raw(2, mask::CREATE, 0, "x")]);
        assert_eq!(answer.events, [event(Kind::Remove, "/w")]);
        assert!(watcher.ended());
    }
}

#[test]
fn lost_events_are_reported() {
    let mut watcher = folder(true);
    let answer = watcher.batch(&[raw(-1, mask::OVERFLOW, 0, "")]);
    assert_eq!(answer, Answer { events: vec![event(Kind::Overflow, "/w")], actions: vec![Action::Rescan] });
}

/// A tree of folders and files with the events that the kernel would give.
#[derive(Default)]
struct Disk {
    /// Each path with the number of its folder, or nothing for a file.
    paths: BTreeMap<PathBuf, Option<Watch>>,
    /// The folders with a watch.
    watched: Vec<Watch>,
    queue: Vec<Raw>,
    names: u32,
}

impl Disk {
    fn note(&mut self, path: &Path, mask: u32, cookie: u32) {
        let folder = path.parent().and_then(|folder| self.paths.get(folder)).copied().flatten().expect("a folder");
        if self.watched.contains(&folder) {
            let bits = if self.paths[path].is_some() { mask | mask::FOLDER } else { mask };
            self.queue.push(raw(
                folder,
                bits,
                cookie,
                path.file_name().and_then(|name| name.to_str()).expect("a name"),
            ));
        }
    }

    fn inside(&self, path: &Path) -> Vec<PathBuf> {
        self.paths.keys().filter(|other| other.starts_with(path)).cloned().collect()
    }

    /// A change that keeps out of `/w` itself. Every name is new, because the kernel does not say which of two folders with
    /// the same name an event is of.
    fn change(&mut self, noise: &mut Noise) {
        self.names += 1;
        let number = self.names;
        let folders: Vec<PathBuf> =
            self.paths.iter().filter(|(_, watch)| watch.is_some()).map(|(path, _)| path.clone()).collect();
        let new = folders[noise.below(folders.len())].join(format!("n{number}"));
        let old: Vec<PathBuf> = self.paths.keys().filter(|path| path.components().count() > 2).cloned().collect();
        match noise.below(5) {
            choice @ (0 | 1) => {
                let watch = (choice == 0).then(|| 1000 + Watch::try_from(number).expect("a small number"));
                self.paths.insert(new.clone(), watch);
                self.note(&new, mask::CREATE, 0);
            }
            2 if !old.is_empty() => {
                let path = &old[noise.below(old.len())];
                for gone in self.inside(path).into_iter().rev() {
                    self.note(&gone, mask::DELETE, 0);
                    if let Some(Some(watch)) = self.paths.remove(&gone)
                        && self.watched.contains(&watch)
                    {
                        self.queue.push(raw(watch, mask::IGNORED, 0, ""));
                    }
                }
            }
            3 if !old.is_empty() => {
                let from = &old[noise.below(old.len())];
                if new.starts_with(from) {
                    return;
                }
                self.note(from, mask::MOVED_FROM, number);
                for path in self.inside(from) {
                    let kind = self.paths.remove(&path).expect("a path");
                    let rest = path.strip_prefix(from).expect("inside");
                    self.paths.insert(new.join(rest).components().collect(), kind);
                }
                self.note(&new, mask::MOVED_TO, number);
            }
            _ if !old.is_empty() => {
                let path = old[noise.below(old.len())].clone();
                if self.paths[&path].is_none() {
                    self.note(&path, mask::MODIFY, 0);
                }
            }
            _ => {}
        }
    }

    /// What the caller of the watcher does with an answer.
    fn act(&mut self, watcher: &mut Watcher, answer: Answer, seen: &mut Seen) {
        let mut waiting = vec![answer];
        while let Some(answer) = waiting.pop() {
            seen.note(&answer.events);
            for action in answer.actions {
                match action {
                    Action::Watch(path) => {
                        let Some(Some(watch)) = self.paths.get(&path).copied() else { continue };
                        if !self.watched.contains(&watch) {
                            self.watched.push(watch);
                        }
                        let entries: Vec<(OsString, bool)> = self
                            .paths
                            .iter()
                            .filter(|(other, _)| other.parent() == Some(&path))
                            .map(|(other, kind)| (other.file_name().expect("a name").to_owned(), kind.is_some()))
                            .collect();
                        waiting.push(watcher.appeared(&path, watch, entries));
                    }
                    Action::Forget(watch) => self.watched.retain(|other| *other != watch),
                    Action::Rescan => {
                        for (path, watch) in &self.paths {
                            let Some(watch) = watch else { continue };
                            watcher.watched(path.clone(), *watch);
                            if !self.watched.contains(watch) {
                                self.watched.push(*watch);
                            }
                        }
                        // The program looks again.
                        seen.0 = self.paths.keys().skip(1).cloned().collect();
                        seen.1 += 1;
                    }
                }
            }
        }
    }
}

/// The paths that a program knows from the events, and how many times it had to look again.
#[derive(Default)]
struct Seen(Vec<PathBuf>, usize);

impl Seen {
    fn note(&mut self, events: &[Event]) {
        for event in events {
            match event.kind {
                Kind::Create => {
                    // Only the events from before it looked again may repeat a path.
                    assert!(self.1 > 0 || !self.0.contains(&event.path), "{event:?}");
                    self.0.push(event.path.clone());
                }
                Kind::Remove => self.0.retain(|path| !path.starts_with(&event.path)),
                Kind::Rename => {
                    let from = event.from.as_ref().expect("the old path");
                    for path in &mut self.0 {
                        if let Ok(rest) = path.strip_prefix(from) {
                            *path = event.path.join(rest).components().collect();
                        }
                    }
                }
                Kind::Modify | Kind::Overflow => {}
            }
        }
    }
}

#[test]
fn the_events_give_the_tree_whatever_the_delay() {
    let mut again = 0;
    for seed in 1..2000 {
        let mut noise = Noise(seed);
        let mut disk = Disk::default();
        disk.paths.insert("/w".into(), Some(ROOT));
        disk.watched.push(ROOT);
        let (mut watcher, mut seen) = (folder(true), Seen::default());
        for _ in 0..60 {
            for _ in 0..noise.below(6) {
                disk.change(&mut noise);
            }
            let read = noise.below(disk.queue.len() + 1);
            let raws: Vec<Raw> = disk.queue.drain(..read).collect();
            let answer = watcher.batch(&raws);
            disk.act(&mut watcher, answer, &mut seen);
        }
        while !disk.queue.is_empty() {
            let raws = std::mem::take(&mut disk.queue);
            let answer = watcher.batch(&raws);
            disk.act(&mut watcher, answer, &mut seen);
        }
        let answer = watcher.settle();
        disk.act(&mut watcher, answer, &mut seen);
        seen.0.sort();
        seen.0.dedup();
        again += usize::from(seen.1 > 0);
        let there: Vec<PathBuf> = disk.paths.into_keys().skip(1).collect();
        assert_eq!(seen.0, there, "seed {seed}");
    }
    assert!(again > 0 && again < 800, "most trees come from the events alone: {again}");
}
