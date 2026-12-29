//! The files that a worker can open, and whether what was read is the same (015 FR-004, FR-009).

use std::fs;
use std::path::{Path, PathBuf};

use rtc_comptime::world::{Read, World, declared_paths, is_same};

/// A folder of its own, removed at the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, files: &[&str]) -> Self {
        let folder = std::env::temp_dir().join(format!("rtc-comptime-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let folder = Self(folder.canonicalize().expect("a folder"));
        for file in files {
            folder.write(file, "text");
        }
        folder
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    }

    fn world(&self, patterns: &[&str]) -> World {
        let patterns = patterns.iter().map(|pattern| (*pattern).to_owned()).collect();
        World { root: self.0.clone(), patterns, time: None }
    }

    /// The files and the folders that `patterns` let a worker open, from this one.
    fn declared(&self, patterns: &[&str]) -> [Vec<String>; 2] {
        let (files, folders) = declared_paths(&self.world(patterns));
        let shown = |path: &Path| path.strip_prefix(&self.0).expect("a path inside").display().to_string();
        [files, folders].map(|paths| paths.iter().map(|path| shown(path)).collect())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_worker_opens_what_is_declared() {
    let folder = Folder::new("declared", &["a/b/c.md", "a/b/c.txt", "a/.env", "d.md", "rt.toml"]);
    assert_eq!(folder.declared(&[]), [vec![], Vec::<String>::new()]);
    let [files, folders] = folder.declared(&["a/**/*.md"]);
    assert_eq!(files, ["a/b/c.md"]);
    assert_eq!(folders, ["", "a", "a/b"]);
    let [files, _] = folder.declared(&["a/**"]);
    assert_eq!(files, ["a/b/c.md", "a/b/c.txt"]);
}

#[test]
fn a_link_does_not_lead_out_of_the_project() {
    let outside = Folder::new("outside", &["secret.md"]);
    let folder = Folder::new("links", &["a/in.md"]);
    std::os::unix::fs::symlink(outside.0.join("secret.md"), folder.0.join("a/out.md")).expect("a link");
    std::os::unix::fs::symlink(folder.0.join("a/in.md"), folder.0.join("a/same.md")).expect("a link");
    let [files, _] = folder.declared(&["a/*.md"]);
    assert_eq!(files, ["a/in.md", "a/in.md"]);
}

#[test]
fn what_was_read_is_the_same_until_it_changes() {
    let folder = Folder::new("same", &["a/b.md"]);
    let world = folder.world(&["a/*.md"]);
    let read = |path: &str, is_folder, text: Option<&str>| Read {
        path: path.to_owned(),
        is_folder,
        hash: text.map(|text| rt_blake3::hash(text.as_bytes())),
    };
    let [file, names, absent] =
        [read("a/b.md", false, Some("text")), read("a", true, Some("b.md")), read("a/c.md", false, None)];
    assert!([&file, &names, &absent].into_iter().all(|read| is_same(&world, read)));
    folder.write("a/d.txt", "not declared");
    assert!(is_same(&world, &names));
    folder.write("a/c.md", "new");
    assert_eq!([&file, &names, &absent].map(|read| is_same(&world, read)), [true, false, false]);
    folder.write("a/b.md", "other");
    assert!(!is_same(&world, &file));
}
