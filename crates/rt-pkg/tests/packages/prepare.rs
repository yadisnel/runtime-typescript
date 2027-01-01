//! The packages on this machine: brought once, checked each time, with and without the network.

use std::fs;

use rt_pkg::lock::{Lock, Package};
use rt_pkg::place::Place;
use rt_pkg::prepare::{Options, Session, changes};
use rt_pkg::store;

use rt_pkg_test::{Folder, Registry, files, manifest, told};

fn app(registry: &Registry, needs: &str, more: &str) -> String {
    format!("{}{}{more}", manifest("app", "1.0.0", needs), registry.table())
}

/// A project with a package of the registry that needs another, one of a folder and one of git.
fn mixed(registry: &Registry) -> Folder {
    registry.publish("a", "1.0.0", "x = \"^1\"");
    registry.publish("x", "1.0.0", "");
    let folder = Folder::new(&[("pay/rt.toml", &manifest("pay", "1.0.0", "")), ("pay/src/mod.ts", "export {};\n")]);
    folder.commit("pay");
    folder.write("own/rt.toml", &manifest("own", "0.1.0", ""));
    let git = format!("file://{}", folder.0.join("pay").display());
    let needs = format!("a = \"1\"\nown = {{ path = \"../own\" }}\npay = {{ git = \"{git}\" }}");
    folder.write("app/rt.toml", &app(registry, &needs, ""));
    folder
}

fn with(folder: &Folder, change: impl Fn(Options) -> Options) -> Session {
    Session::open(&folder.0.join("app"), change(folder.options())).expect("a project")
}

#[test]
fn every_kind_of_package_is_brought_and_then_needs_no_network() {
    let registry = Registry::new();
    let folder = mixed(&registry);
    let (lock, changes) = folder.session("app").ready().expect("the packages");
    let told_changes: Vec<String> = changes.iter().map(ToString::to_string).collect();
    assert_eq!(told_changes[..2], ["added a 1.0.0", "added own 0.1.0"]);
    assert!(told_changes[2].starts_with("added pay 1.0.0 (") && told_changes[3] == "added x 1.0.0");
    let written = folder.read("app/rt.lock");
    registry.asked();
    let strict = |options| Options { is_offline: true, is_locked: true, ..options };
    let (again, changes) = with(&folder, strict).ready().expect("the same");
    assert_eq!((again.text(), changes.len()), (lock.text(), 0));
    assert_eq!((folder.read("app/rt.lock"), registry.asked().len()), (written, 0));

    let place = Place::of(&folder.0.join("app")).expect("a project");
    let reached = place.reached(&place.roots[0], Some(&folder.options().cache)).expect("the packages");
    assert_eq!(reached.found.keys().map(String::as_str).collect::<Vec<_>>(), ["a", "own", "pay", "x"]);
    assert_eq!(reached.found["a"].needs.iter().map(String::as_str).collect::<Vec<_>>(), ["x"]);
    assert_eq!(reached.found["own"].folder, folder.0.join("own"));
    assert!(reached.missing.is_empty());
    assert_eq!(
        fs::read_to_string(reached.found["x"].folder.join("src/mod.ts")).expect("a file"),
        "export const version = \"1.0.0\";\n"
    );
}

#[test]
fn a_project_without_packages_writes_no_lock() {
    let registry = Registry::new();
    let folder = Folder::new(&[("app/rt.toml", &app(&registry, "", ""))]);
    let strict = |options| Options { is_locked: true, ..options };
    assert_eq!(with(&folder, strict).ready().expect("nothing").1, []);
    assert!(!folder.0.join("app/rt.lock").exists() && !folder.0.join("cache").exists());
}

#[test]
fn what_nobody_has_brought_is_missing() {
    let registry = Registry::new();
    let folder = mixed(&registry);
    let place = Place::of(&folder.0.join("app")).expect("a project");
    let reached = place.reached(&place.roots[0], Some(&folder.options().cache)).expect("the packages");
    assert_eq!(reached.missing.iter().map(String::as_str).collect::<Vec<_>>(), ["a", "pay"]);
    assert_eq!(reached.found.len(), 1);
}

#[test]
fn a_lock_that_would_change_stops_a_locked_build() {
    let registry = Registry::new();
    let folder = mixed(&registry);
    let strict = |options| Options { is_locked: true, ..options };
    let found = told(&with(&folder, strict).ready().expect_err("no lock"));
    assert!(found.starts_with("dep::locked: `rt.lock` is not what `rt.toml` asks for\n  added a 1.0.0\n"), "{found}");
    assert!(!folder.0.join("app/rt.lock").exists());
}

#[test]
fn a_changed_archive_stops_the_build_and_a_changed_cache_is_brought_again() {
    let registry = Registry::new();
    let folder = mixed(&registry);
    let (lock, _) = folder.session("app").ready().expect("the packages");
    let stored = store::folder(&folder.options().cache, lock.packages[0].checksum.as_deref().expect("a checksum"));
    fs::write(stored.join("src/mod.ts"), "changed").expect("the file");
    folder.session("app").ready().expect("it is brought again");
    assert!(fs::read_to_string(stored.join("src/mod.ts")).expect("a file").starts_with("export const"));
    fs::remove_dir_all(&stored).expect("it goes");
    let offline = |options| Options { is_offline: true, ..options };
    assert!(told(&with(&folder, offline).ready().expect_err("no network")).starts_with("dep::source: `a` 1.0.0"));
    registry.spoil("a", "1.0.0");
    assert!(told(&folder.session("app").ready().expect_err("another")).starts_with("dep::checksum: "));
}

#[test]
fn an_archive_with_another_package_or_with_git_is_refused() {
    let registry = Registry::new();
    let folder = Folder::new(&[("app/rt.toml", &app(&registry, "a = \"1\"", ""))]);
    let ready = |text: &str| {
        registry.put("a", "1.0.0", "", "", &files(&[("rt.toml", text)]));
        told(&folder.session("app").ready().expect_err(text))
    };
    assert!(ready(&manifest("b", "1.0.0", "")).contains("a package that says it is another"));
    assert!(ready(&manifest("a", "1.0.1", "")).contains("a package that says it is another"));
    let git = "x = { git = \"https://x.example/p\" }";
    assert!(ready(&manifest("a", "1.0.0", git)).starts_with("dep::archive: the package `a` 1.0.0 needs `x` from git"));
    assert!(ready(&manifest("a", "1.0.0", "x = { path = \"../x\" }")).contains("only its author has"));
    assert!(ready("[").starts_with("project::manifest: "));
    registry.put("a", "1.0.0", "", "", &files(&[("src/mod.ts", "")]));
    assert!(told(&folder.session("app").ready().expect_err("none")).contains("has no `rt.toml`"));
}

#[test]
fn vendored_packages_need_neither_cache_nor_network() {
    let registry = Registry::new();
    let folder = mixed(&registry);
    let vendor = folder.0.join("app/vendor");
    assert_eq!(folder.session("app").vendor(&vendor).expect("the folder"), ["a", "pay", "x"]);
    let policy = "\n[dependencies.policy]\nvendor = \"vendor\"\n";
    folder.write("app/rt.toml", &format!("{}{policy}", folder.read("app/rt.toml")));
    fs::remove_dir_all(folder.0.join("cache")).expect("no cache");
    fs::remove_dir_all(folder.0.join("pay")).expect("no repository");
    let strict = |options| Options { is_offline: true, is_locked: true, ..options };
    with(&folder, strict).ready().expect("the folder is enough");
    assert!(!folder.0.join("cache").exists());
    let place = Place::of(&folder.0.join("app")).expect("a project");
    assert_eq!(place.reached(&place.roots[0], None).expect("the packages").found["x"].folder, vendor.join("x"));

    folder.write("app/vendor/x/src/mod.ts", "changed");
    let found = told(&with(&folder, strict).ready().expect_err("changed"));
    assert!(found.starts_with("dep::checksum: ") && found.contains("vendor/x"), "{found}");
    folder.write("app/other/mine.ts", "");
    let found = told(&folder.session("app").vendor(&folder.0.join("app/other")).expect_err("not ours"));
    assert!(found.contains("has files that `rt vendor` did not write") || found.starts_with("dep::"), "{found}");
    assert!(folder.0.join("app/other/mine.ts").is_file());
}

#[test]
fn a_new_dependency_goes_to_the_folder_of_vendor() {
    let registry = Registry::new();
    registry.publish("x", "1.0.0", "");
    registry.publish("@acme/y", "1.0.0", "");
    let policy = "\n[dependencies.policy]\nvendor = \"vendor\"\n";
    let folder = Folder::new(&[("app/rt.toml", &app(&registry, "x = \"1\"", policy))]);
    folder.session("app").ready().expect("the packages");
    folder.write("app/rt.toml", &app(&registry, "\"@acme/y\" = \"1\"", policy));
    folder.session("app").ready().expect("the packages");
    assert!(folder.0.join("app/vendor/@acme/y/rt.toml").is_file() && !folder.0.join("app/vendor/x").exists());
    folder.session("app").ready().expect("nothing changes");
}

#[test]
fn the_folder_of_vendor_leaves_those_at_its_side() {
    let registry = Registry::new();
    let folder = mixed(&registry);
    folder.write("app/lib.new/mine.ts", "mine");
    folder.session("app").vendor(&folder.0.join("app/lib.v1")).expect("the folder");
    assert_eq!(folder.read("app/lib.new/mine.ts"), "mine");
    let names = fs::read_dir(folder.0.join("app")).expect("the folder").flatten();
    let mut names: Vec<String> = names.map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["lib.new", "lib.v1", "rt.lock", "rt.toml"]);
}

#[test]
fn only_a_git_package_is_told_with_its_commit() {
    let one = |source: &str| Package {
        name: "a".to_owned(),
        version: "1.0.0".to_owned(),
        source: source.to_owned(),
        checksum: None,
        signer: None,
        is_proven: false,
        dependencies: Vec::new(),
    };
    let told = |source: &str| {
        let lock = Lock { packages: vec![one(source)], crates: Vec::new() };
        changes(&Lock::default(), &lock)[0].to_string()
    };
    assert_eq!(told("path+../c#ñandúes"), "added a 1.0.0");
    assert_eq!(told("git+https://x.example/a#0123456789"), "added a 1.0.0 (0123456)");
}
