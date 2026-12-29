//! How a check reads the disk (006 FR-015).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use rt_project::analysis::analyse;
use rt_project::disk::{Changed, Disk};
use rt_project::linted::linted;
use rt_project::pool::{Threads, deep};
use rt_project::project::Project;
use rtc_resolve::provider::{Entry, SourceProvider};

/// The disk, with how many times each folder is listed and each path is followed.
#[derive(Default)]
struct Counted {
    listed: Mutex<BTreeMap<String, usize>>,
    followed: Mutex<BTreeMap<String, usize>>,
}

fn count(counts: &Mutex<BTreeMap<String, usize>>, path: &str) {
    *counts.lock().expect("the counts").entry(path.to_owned()).or_default() += 1;
}

impl SourceProvider for Counted {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        Disk.read(path)
    }

    fn entries(&self, dir: &str) -> Option<Vec<Entry>> {
        count(&self.listed, dir);
        Disk.entries(dir)
    }

    fn real_path(&self, path: &str) -> Option<String> {
        count(&self.followed, path);
        Disk.real_path(path)
    }
}

impl Counted {
    fn most(&self) -> (usize, usize) {
        let most = |counts: &Mutex<BTreeMap<String, usize>>| {
            counts.lock().expect("the counts").values().copied().max().unwrap_or(0)
        };
        (most(&self.listed), most(&self.followed))
    }
}

/// A folder of its own, removed at the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let folder = std::env::temp_dir().join(format!("rt-project-{name}-{}", std::process::id()));
        for (path, text) in files {
            let path = folder.join(path);
            fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
            fs::write(path, text).expect("the file");
        }
        Self(folder.canonicalize().expect("the folder"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_check_reads_each_folder_once() {
    let folder = Folder::new(
        "once",
        &[
            ("rt.toml", "[package]\nname = \"app\"\nversion = \"1.0.0\"\n"),
            (
                "src/main.ts",
                "import { a } from \"./lib/a\";\nimport { b } from \"./lib/b\";\nexport const c = a + b;\n",
            ),
            ("src/lib/a.ts", "import { b } from \"./b\";\nexport const a = b;\n"),
            ("src/lib/b.ts", "export const b = 1;\n"),
        ],
    );
    let project = Project::find(&folder.0, None).expect("the project");
    deep(|| {
        let files = Counted::default();
        let analysis = analyse(&project, &[], Threads(4), &files).expect("a check");
        assert_eq!((analysis.graph.modules.len(), analysis.found.len()), (3, 0));
        assert_eq!(files.most(), (1, 1));
        let files = Counted::default();
        linted(&project, &[], Threads(4), &files).expect("a check");
        assert_eq!(files.most(), (1, 1));
    });
}

#[test]
fn a_link_to_a_folder_is_a_folder_and_a_file_in_memory_is_the_one_read() {
    let folder = Folder::new("links", &[("real/a.ts", "1"), ("b.ts", "2")]);
    std::os::unix::fs::symlink(folder.0.join("real"), folder.0.join("linked")).expect("the link");
    std::os::unix::fs::symlink(folder.0.join("nothing"), folder.0.join("broken")).expect("the link");
    let path = folder.0.to_str().expect("UTF-8");
    let found = Disk.entries(path).expect("the entries");
    let found: Vec<(&str, bool)> = found.iter().map(|entry| (entry.name.as_str(), entry.dir)).collect();
    assert_eq!(found, [("b.ts", false), ("broken", false), ("linked", true), ("real", true)]);
    let changed = Changed(BTreeMap::from([(format!("{path}/b.ts"), b"3".to_vec())]));
    assert_eq!(changed.read(&format!("{path}/b.ts")), Some(b"3".to_vec()));
    assert_eq!(changed.read(&format!("{path}/real/a.ts")), Some(b"1".to_vec()));
}

#[test]
fn a_file_that_is_only_in_memory_is_in_its_folder() {
    let folder = Folder::new("memory", &[("b.ts", "2")]);
    let path = folder.0.to_str().expect("UTF-8");
    let new = ["a.ts", "b.ts", "new/c.ts"].map(|name| (format!("{path}/{name}"), b"3".to_vec()));
    let changed = Changed(BTreeMap::from(new));
    let names = |dir: &str| {
        let found = changed.entries(dir)?;
        Some(found.into_iter().map(|entry| (entry.name, entry.dir)).collect::<Vec<_>>())
    };
    let is = |all: &[(&str, bool)]| Some(all.iter().map(|(name, dir)| ((*name).to_owned(), *dir)).collect());
    assert_eq!(names(path), is(&[("a.ts", false), ("b.ts", false), ("new", true)]));
    assert_eq!(names(&format!("{path}/new")), is(&[("c.ts", false)]));
    assert_eq!(names(&format!("{path}/none")), None);
    assert_eq!(changed.real_path(&format!("{path}/a.ts")), Some(format!("{path}/a.ts")));
    assert_eq!(changed.real_path(&format!("{path}/d.ts")), None);
}

/// A folder of `files` with the manifest of the library, which `path` holds.
fn library(name: &str, path: &str) -> Folder {
    let manifest = "[package]\nname = \"std\"\nversion = \"1.0.0\"\n\n[package.exports]\n\"./lang/native\" = \"lang/native.ts\"\n\"./num\" = \"num/mod.ts\"\n";
    let files = [
        ("rt.toml", manifest),
        ("lang/native.ts", "export {};\n"),
        ("num/mod.ts", "import { one } from \"rt:result\";\nexport const two: number = one + one;\n"),
        ("result/mod.ts", "export const one: number = 1;\n"),
    ];
    let paths: Vec<(String, &str)> = files.iter().map(|(file, text)| (format!("{path}/{file}"), *text)).collect();
    let files: Vec<(&str, &str)> = paths.iter().map(|(file, text)| (&**file, *text)).collect();
    Folder::new(name, &files)
}

/// The errors of the project in `path` of a folder.
fn errors(folder: &Folder, path: &str) -> usize {
    let project = Project::find(&folder.0.join(path), None).expect("the project");
    deep(|| analyse(&project, &[], Threads(1), &Disk).expect("a check").found.len())
}

#[test]
fn the_standard_library_imports_its_own_modules() {
    assert_eq!(errors(&library("library", "std"), "std"), 0);
    // A package that is not in the folder `std/` takes them from the toolchain, as any other.
    assert_eq!(errors(&library("no-library", "other"), "other"), 1);
}
