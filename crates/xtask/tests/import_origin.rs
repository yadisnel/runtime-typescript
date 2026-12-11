//! Story 1 of 001: `cargo xtask import` brings a crate with its tests and license files, strips its third-party
//! dependencies, and records every file; `origin --write` and `--check` keep the inventory current (FR-017, FR-022).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use xtask::{check_deps, import, origin};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("rt-import-{tag}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("dir");
        Dir(path)
    }
    fn write(&self, rel: &str, text: &str) {
        let full = self.0.join(rel);
        fs::create_dir_all(full.parent().expect("parent")).expect("dir");
        fs::write(full, text).expect("write");
    }
    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.0.join(rel)).expect("read")
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn source() -> Dir {
    let src = Dir::new("src");
    src.write(
        "Cargo.toml",
        "[package]\nname = \"left-math\"\nversion = \"1.2.0\"\nlicense = \"MIT OR Apache-2.0\"\n\n[dependencies]\n\
         serde = \"1\"\nhelper = { path = \"../helper\" }\n\n[dev-dependencies]\nproptest = { version = \"1\" }\n",
    );
    src.write("src/lib.rs", "//! math\npub fn add(a: u8, b: u8) -> u8 { a + b }\n");
    src.write("tests/add.rs", "#[test]\nfn adds() {}\n");
    src.write("LICENSE-MIT", "MIT text\n");
    src.write("LICENSE-APACHE", "Apache text\n");
    src.write("NOTICE", "notice\n");
    src.write("target/debug/junk", "x\n");
    src.write(".git/HEAD", "ref\n");
    src
}

fn repository() -> Dir {
    let repo = Dir::new("repo");
    repo.write("Cargo.lock", "version = 4\n");
    repo.write(
        "docs/origin.md",
        "# Origin\n\n## Imported code\n\n| Original | rt crate | License | Used by |\n| --- | --- | --- | --- |\n\
         | `left-math` | `rt-math` | MIT OR Apache-2.0 | 001 |\n\n## Fix log\n\n| Date | Crate |\n| --- | --- |\n",
    );
    repo
}

fn root(dir: &Dir) -> &Path {
    &dir.0
}

#[test]
fn import_copies_renames_strips_and_records() {
    let (src, repo) = (source(), repository());
    let report = import::import(root(&repo), root(&src), "abc1234", "rt-math").expect("import");
    assert_eq!(report.removed_dependencies, ["proptest", "serde"]);
    let toml = repo.read("crates/rt-math/Cargo.toml");
    assert!(toml.contains("name = \"rt-math\""));
    assert!(!toml.contains("serde") && !toml.contains("proptest"));
    assert!(toml.contains("helper = { path = \"../helper\" }"));
    assert_eq!(repo.read("crates/rt-math/tests/add.rs"), "#[test]\nfn adds() {}\n");
    assert!(root(&repo).join("crates/rt-math/LICENSE-APACHE").is_file());
    assert!(!root(&repo).join("crates/rt-math/target").exists());
    assert!(!root(&repo).join("crates/rt-math/.git").exists());
    let doc = repo.read("docs/origin.md");
    assert!(doc.contains("| `src/lib.rs` | `crates/rt-math/src/lib.rs` |"));
    assert!(doc.contains("### `crates/rt-math` from `left-math` at `abc1234`"));
    assert!(doc.contains("| `Cargo.toml` | `crates/rt-math/Cargo.toml` |") && doc.contains("| adapted |"));
    assert!(doc.find(origin::START).expect("start") < doc.find("## Fix log").expect("fix log"));
    assert_eq!(check_deps::check(root(&repo)).expect("check"), Vec::new());
    assert_eq!(origin::check(root(&repo)), Ok(()));
}

#[test]
fn importing_twice_into_the_same_crate_is_refused() {
    let (src, repo) = (source(), repository());
    import::import(root(&repo), root(&src), "abc1234", "rt-math").expect("first import");
    let error = import::import(root(&repo), root(&src), "abc1234", "rt-math").expect_err("second import");
    assert!(error.contains("already exists"), "{error}");
}

#[test]
fn import_from_a_missing_source_fails() {
    let repo = repository();
    let error = import::import(root(&repo), Path::new("/no/such/crate"), "abc", "rt-x").expect_err("missing");
    assert!(error.contains("Cargo.toml"), "{error}");
}

#[test]
fn origin_check_sees_new_and_removed_files_until_write() {
    let (src, repo) = (source(), repository());
    import::import(root(&repo), root(&src), "abc1234", "rt-math").expect("import");
    repo.write("crates/rt-math/src/extra.rs", "//! rt code\n");
    fs::remove_file(root(&repo).join("crates/rt-math/NOTICE")).expect("remove");
    assert_eq!(
        xtask::run_check_deps(root(&repo)),
        Err(xtask::Error::Failed("check-deps: 3 findings".to_owned())),
        "check-deps includes origin --check"
    );
    let error = origin::check(root(&repo)).expect_err("stale");
    assert!(error.contains("origin --write"), "{error}");
    origin::write(root(&repo)).expect("write");
    assert_eq!(origin::check(root(&repo)), Ok(()));
    let doc = repo.read("docs/origin.md");
    assert!(doc.contains("| — | `crates/rt-math/src/extra.rs` | — | new |"));
    assert!(doc.contains("`crates/rt-math/NOTICE`") && doc.contains("| removed |"));
}

#[test]
fn a_changed_kept_file_is_caught_and_adapted_rows_survive_write() {
    let (src, repo) = (source(), repository());
    import::import(root(&repo), root(&src), "abc1234", "rt-math").expect("import");
    repo.write("crates/rt-math/src/lib.rs", "//! math, changed\n");
    let kinds: Vec<_> = check_deps::check(root(&repo)).expect("check").iter().map(check_deps::Finding::kind).collect();
    assert_eq!(kinds, ["changed-kept-file"]);
    let doc = repo.read("docs/origin.md");
    let fixed = doc
        .lines()
        .map(|line| {
            if line.contains("`crates/rt-math/src/lib.rs`") {
                line.replace("| kept | |", "| adapted | renamed module |")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    repo.write("docs/origin.md", &fixed);
    origin::write(root(&repo)).expect("write");
    assert!(repo.read("docs/origin.md").contains("| adapted | renamed module |"));
    assert_eq!(check_deps::check(root(&repo)).expect("check"), Vec::new());
}
