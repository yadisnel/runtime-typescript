//! The store of the cache: entries and their keys, damage, several builds at once and trimming.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, SystemTime};

use rtc_cache::trim::Trimmed;
use rtc_cache::{Found, Inputs, Key, Kind, Store};

const OBJECT: Kind<'_> = Kind::Object { backend: "cranelift", target: "linux-arm64" };
const DAY: Duration = Duration::from_hours(24);

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!("rt-cache-test-{}-{number}", std::process::id())))
    }

    fn store(&self) -> Store {
        Store::new(self.0.clone())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn key(number: u8) -> Key {
    Key([number; 32])
}

fn entry(content: &[u8]) -> Found {
    Found::Entry(content.to_vec())
}

fn mark(path: &Path, when: SystemTime) {
    File::options().write(true).open(path).and_then(|file| file.set_modified(when)).expect("marked");
}

#[test]
fn an_entry_is_read_by_its_kind_and_its_key() {
    let folder = Folder::new();
    let store = folder.store();
    assert_eq!(store.get(Kind::Parse, &key(1)), Found::Missing);
    for (kind, content) in [(Kind::Parse, "parse"), (Kind::Check, "check"), (Kind::Ir, ""), (OBJECT, "object")] {
        store.put(kind, &key(1), content.as_bytes()).expect("written");
        assert_eq!(folder.store().get(kind, &key(1)), entry(content.as_bytes()), "another build reads it");
    }
    assert_eq!(store.get(Kind::Parse, &key(1)), entry(b"parse"));
    store.put(Kind::Parse, &key(1), b"again").expect("written");
    assert_eq!(store.get(Kind::Parse, &key(1)), entry(b"again"));
    let x64 = Kind::Object { backend: "cranelift", target: "linux-x64" };
    assert_eq!(store.get(x64, &key(1)), Found::Missing);
    assert_eq!(store.counts(), (2, 2));
    let name = "01".repeat(32);
    let object = folder.0.join("v1/obj/cranelift/linux-arm64").join(format!("{name}.o"));
    assert_eq!(store.path(OBJECT, &key(1)), object);
    assert_eq!(store.link_folder("linux-x64", "release"), folder.0.join("v1/link/linux-x64/release"));
    assert_eq!(store.path(Kind::Ir, &key(1)), folder.0.join("v1/ir").join(format!("{name}.bin")));
}

#[test]
fn a_damaged_entry_is_removed_and_never_used() {
    let folder = Folder::new();
    let store = folder.store();
    let path = store.path(Kind::Check, &key(2));
    let damages: [fn(&mut Vec<u8>); 5] = [
        |bytes| bytes.truncate(bytes.len() - 1),
        |bytes| bytes.truncate(7),
        Vec::clear,
        |bytes| bytes[0] ^= 1,
        |bytes| *bytes.last_mut().expect("bytes") ^= 1,
    ];
    for damage in damages {
        store.put(Kind::Check, &key(2), b"a summary").expect("written");
        let mut bytes = fs::read(&path).expect("read");
        damage(&mut bytes);
        fs::write(&path, bytes).expect("written");
        assert_eq!(store.get(Kind::Check, &key(2)), Found::Damaged(path.clone()));
        assert_eq!(store.get(Kind::Check, &key(2)), Found::Missing, "it is gone");
    }
    store.put(Kind::Check, &key(2), b"a summary").expect("written");
    assert_eq!(store.get(Kind::Check, &key(2)), entry(b"a summary"));
}

/// Reads one entry until `ended`: each time it is one of `contents`, or nothing yet.
fn read_until(ended: &AtomicBool, store: &Store, contents: &[Vec<u8>]) {
    while !ended.load(Ordering::Relaxed) {
        match store.get(Kind::Ir, &key(3)) {
            Found::Entry(content) => assert!(contents.contains(&content)),
            Found::Missing => {}
            Found::Damaged(path) => panic!("{} is damaged", path.display()),
        }
    }
}

#[test]
fn builds_at_once_only_see_whole_entries() {
    let folder = Folder::new();
    let ended = AtomicBool::new(false);
    // The contents of one key are equal in a build; here they differ in length, so that a mix of two shows.
    let contents: Vec<Vec<u8>> = (1..=4_u8).map(|n| vec![n; usize::from(n) * 30_000]).collect();
    thread::scope(|scope| {
        let write = |content| {
            let store = folder.store();
            scope.spawn(move || (0..100).all(|_| store.put(Kind::Ir, &key(3), content).is_ok()))
        };
        let writers: Vec<_> = contents.iter().map(Vec::as_slice).map(write).collect();
        for _ in 0..2 {
            scope.spawn(|| read_until(&ended, &folder.store(), &contents));
        }
        let written: Vec<_> = writers.into_iter().map(thread::ScopedJoinHandle::join).collect();
        ended.store(true, Ordering::Relaxed);
        assert!(written.iter().all(|all| matches!(all, Ok(true))));
    });
    let left = fs::read_dir(folder.0.join("v1/ir")).expect("the folder").count();
    assert_eq!(left, 1, "nothing half written stays");
}

#[test]
fn one_build_links_at_a_time() {
    let folder = Folder::new();
    let linking = AtomicU32::new(0);
    let link = || {
        let store = folder.store();
        for _ in 0..20 {
            let lock = store.lock_link().expect("the lock");
            assert_eq!(linking.fetch_add(1, Ordering::SeqCst), 0);
            thread::sleep(Duration::from_micros(200));
            linking.fetch_sub(1, Ordering::SeqCst);
            drop(lock);
        }
    };
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(link);
        }
    });
}

#[test]
fn what_cannot_be_written_is_an_error_and_what_cannot_be_read_is_missing() {
    let folder = Folder::new();
    fs::write(&folder.0, "a file").expect("written");
    let store = folder.store();
    assert!(store.put(Kind::Parse, &key(4), b"").is_err() && store.lock_link().is_err());
    assert_eq!(store.get(Kind::Parse, &key(4)), Found::Missing);
    fs::remove_file(&folder.0).expect("removed");
    // A folder in the place of the entry: the rename fails, and the file written is not left.
    fs::create_dir_all(store.path(Kind::Parse, &key(4)).join("inside")).expect("made");
    assert!(store.put(Kind::Parse, &key(4), b"").is_err());
    assert_eq!(fs::read_dir(folder.0.join("v1/parse")).expect("the folder").count(), 1);
}

#[test]
fn trimming_removes_what_was_used_least_recently() {
    let folder = Folder::new();
    let store = folder.store();
    // Each entry takes 100 bytes with its checksum; the first is the oldest.
    for number in 0..4 {
        store.put(Kind::Ir, &key(number), &[number; 68]).expect("written");
        mark(&store.path(Kind::Ir, &key(number)), SystemTime::now() - DAY * (10 - u32::from(number)));
    }
    assert_eq!(store.trim(400), Trimmed::default());
    assert_eq!(store.get(Kind::Ir, &key(0)), entry(&[0; 68]), "a read makes it the last used");
    assert_eq!(store.trim(250), Trimmed { files: 2, bytes: 200 });
    let kept = [0, 1, 2, 3].map(|number| store.path(Kind::Ir, &key(number)).exists());
    assert_eq!(kept, [true, false, false, true]);
    let old = folder.0.join("v0/ir/entry.bin");
    fs::create_dir_all(old.parent().expect("a folder")).expect("made");
    fs::write(&old, [0; 50]).expect("written");
    mark(&old, SystemTime::now() - DAY * 30);
    assert_eq!(store.trim(200), Trimmed { files: 1, bytes: 50 }, "entries of another version go too");
}

#[test]
fn trimming_a_project_leaves_its_last_link_and_what_is_no_entry() {
    let folder = Folder::new();
    let store = folder.store();
    for number in 0..2 {
        store.put(Kind::Ir, &key(number), &[number; 68]).expect("written");
        mark(&store.path(Kind::Ir, &key(number)), SystemTime::now() - DAY * (2 - u32::from(number)));
    }
    let others = [store.link_folder("linux-x64", "release").join("0.o"), folder.0.join("dev/app")];
    let before = [folder.0.join("v0/link/linux-x64/release/0.o")];
    for path in others.iter().chain(&before) {
        fs::create_dir_all(path.parent().expect("a folder")).expect("made");
        fs::write(path, [0; 50]).expect("written");
        mark(path, SystemTime::now() - DAY * 30);
    }
    assert_eq!(store.trim_entries(250), Trimmed::default());
    assert_eq!(store.trim_entries(100), Trimmed { files: 2, bytes: 150 }, "the link of another version is no use");
    assert_eq!([0, 1].map(|number| store.path(Kind::Ir, &key(number)).exists()), [false, true]);
    assert!(others.iter().all(|path| path.exists()) && !before[0].exists());
}

#[test]
fn trimming_removes_what_killed_builds_left() {
    let folder = Folder::new();
    let store = folder.store();
    store.put(Kind::Parse, &key(5), b"kept").expect("written");
    let half = folder.0.join("v1/parse/.writing-1-1");
    fs::write(&half, "half").expect("written");
    assert_eq!(store.trim(1000), Trimmed::default(), "a build may be writing it");
    mark(&half, SystemTime::now() + DAY);
    assert_eq!(store.trim(1000), Trimmed::default(), "its time says nothing");
    mark(&half, SystemTime::now() - DAY);
    assert_eq!(store.trim(1000), Trimmed { files: 1, bytes: 4 });
    drop(store.lock_link().expect("the lock"));
    assert_eq!(store.trim(0), Trimmed { files: 1, bytes: 36 });
    assert!(folder.0.join("v1/link.lock").exists(), "a build may hold it");
    assert_eq!(Folder::new().store().trim(0), Trimmed::default());
}

#[test]
fn a_key_changes_with_each_input() {
    let interfaces = [("./a", [1; 32]), ("./b", [2; 32])];
    let base = Inputs {
        toolchain: "0.1.0",
        abi: 1,
        module: b"export const a = 1;",
        interfaces: &interfaces,
        options: &[("mode", "development"), ("target", "linux-x64")],
        facts: b"",
    };
    let keys = [
        base.key("ir"),
        base.key("obj"),
        Inputs { toolchain: "0.1.1", ..base }.key("ir"),
        Inputs { abi: 2, ..base }.key("ir"),
        Inputs { module: b"export const a = 2;", ..base }.key("ir"),
        Inputs { interfaces: &interfaces[..1], ..base }.key("ir"),
        Inputs { interfaces: &[("./a", [1; 32]), ("./b", [3; 32])], ..base }.key("ir"),
        Inputs { interfaces: &[("./a", [2; 32]), ("./b", [1; 32])], ..base }.key("ir"),
        Inputs { interfaces: &[("./a", [1; 32]), ("./c", [2; 32])], ..base }.key("ir"),
        Inputs { options: &[("mode", "release"), ("target", "linux-x64")], ..base }.key("ir"),
        Inputs { options: &[("mode", "development")], ..base }.key("ir"),
        Inputs { facts: b"inlined", ..base }.key("ir"),
    ];
    for (at, key) in keys.iter().enumerate() {
        assert!(!keys[..at].contains(key), "the key {at} is that of another build");
    }
    assert_eq!(base.key("ir"), keys[0]);
    // The same bytes in a row, cut in another place.
    let cut = |toolchain, facts| Inputs { toolchain, facts, ..Inputs::default() }.key("ir");
    assert_ne!(cut("ab", b"c"), cut("a", b"bc"));
    assert_eq!(key(0xab).to_string(), "ab".repeat(32));
}

#[test]
fn a_cache_takes_the_entries_of_another() {
    let (from, to) = (Folder::new(), Folder::new());
    let (old, new) = (from.store(), to.store());
    old.put(OBJECT, &key(1), b"object").expect("written");
    let place = old.path(OBJECT, &key(1));
    let path = place.strip_prefix(old.root()).expect("inside").to_str().expect("UTF-8");
    let bytes = fs::read(&place).expect("the entry");
    assert!(new.take(path, &bytes).expect("written"));
    assert_eq!(new.get(OBJECT, &key(1)), entry(b"object"));
    assert!(!new.take(path, &bytes).expect("read"), "it is there");
    let mut cut = bytes.clone();
    cut[0] ^= 1;
    for (path, bytes) in [
        ("v0/obj/a.o", &bytes),
        ("../v1/obj/a.o", &bytes),
        ("/v1/obj/a.o", &bytes),
        ("v1/obj/a.o", &cut),
        ("v1/obj/a.o", &Vec::new()),
    ] {
        assert!(!new.take(path, bytes).expect("nothing to write"), "{path}");
    }
    assert!(!to.0.join("v1/obj/a.o").exists());
}
