//! The lock that the manifests give: every source, what stays and what each conflict says.

use rt_pkg::lock::Lock;
use rt_pkg::resolve::Update;
use rt_pkg::version::Version;

use rt_pkg_test::{Folder, Registry, manifest, told};

/// A project that needs what the lines say.
fn project(registry: &Registry, needs: &str) -> Folder {
    let folder = Folder::new(&[]);
    ask(&folder, registry, needs);
    folder
}

fn ask(folder: &Folder, registry: &Registry, needs: &str) {
    folder.write("app/rt.toml", &format!("{}{}", manifest("app", "1.0.0", needs), registry.table()));
}

fn versions(lock: &Lock) -> String {
    let one = |package: &rt_pkg::lock::Package| format!("{} {}", package.name, package.version);
    lock.packages.iter().map(one).collect::<Vec<_>>().join(", ")
}

fn resolved(folder: &Folder, update: &Update) -> Result<String, String> {
    folder.session("app").resolved(update).map(|lock| versions(&lock)).map_err(|trouble| told(&trouble))
}

fn first(folder: &Folder) -> Result<String, String> {
    resolved(folder, &Update::Nothing)
}

#[test]
fn the_highest_versions_that_fit_are_chosen() {
    let registry = Registry::new();
    for version in ["1.0.0", "1.2.0", "1.3.0-beta", "2.0.0"] {
        registry.publish("x", version, "");
    }
    registry.publish("a", "1.0.0", "x = \"^1\"");
    let folder = project(&registry, "a = \"1\"");
    assert_eq!(first(&folder), Ok("a 1.0.0, x 1.2.0".to_owned()));
    ask(&folder, &registry, "x = \"^1.3.0-beta\"");
    assert_eq!(first(&folder), Ok("x 1.3.0-beta".to_owned()));
    ask(&folder, &registry, "");
    assert_eq!(first(&folder), Ok(String::new()));
}

#[test]
fn a_withdrawn_version_and_one_of_another_rt_are_left_out() {
    let registry = Registry::new();
    registry.publish("x", "1.0.0", "");
    registry.publish_with("x", "1.1.0", "", ",\"rt\":\">=900\"");
    registry.publish_with("x", "1.2.0", "", ",\"yanked\":true");
    let folder = project(&registry, "x = \"^1\"");
    assert_eq!(first(&folder), Ok("x 1.0.0".to_owned()));
    ask(&folder, &registry, "x = \"^1.1\"");
    let found = first(&folder).expect_err("none");
    assert!(found.starts_with(
        "dep::not-found: no version of `x` is `^1.1`\n  the highest version is 1.1.0\n  it needs rt >=900"
    ));
}

#[test]
fn a_conflict_has_the_chain_of_each_requirement() {
    let registry = Registry::new();
    registry.publish("x", "1.0.0", "");
    registry.publish("x", "2.0.0", "");
    registry.publish("a", "1.0.0", "x = \"^1\"");
    registry.publish("b", "1.0.0", "x = \"^2\"");
    let folder = project(&registry, "a = \"*\"\nb = \"*\"");
    let wanted = "dep::conflict: no version of `x` fits every requirement\n  a → x ^1\n  b → x ^2";
    assert_eq!(first(&folder), Err(wanted.to_owned()));
}

#[test]
fn a_name_that_the_registry_does_not_have_is_told() {
    let registry = Registry::new();
    let folder = project(&registry, "nobody-has-this = \"1\"");
    let missing = first(&folder).expect_err("none");
    assert!(missing.starts_with("dep::not-found: the registry `http://"), "{missing}");
    ask(&folder, &registry, "express = \"4\"");
    let npm = first(&folder).expect_err("none");
    assert!(npm.starts_with("dep::npm: ") && npm.contains("\n  "), "{npm}");
    ask(&folder, &registry, "x = { version = \"1\", registry = \"own\" }");
    assert!(first(&folder).expect_err("none").contains("`own`, which `[registries]` does not have"));
}

#[test]
fn a_locked_version_stays_until_somebody_updates_it() {
    let registry = Registry::new();
    registry.publish("x", "1.0.0", "");
    registry.publish("y", "1.0.0", "");
    let folder = project(&registry, "x = \"^1\"\ny = \"^1\"");
    folder.session("app").ready().expect("the packages");
    registry.publish("x", "1.1.0", "");
    registry.publish("x", "1.2.0", "");
    registry.publish("y", "1.1.0", "");
    assert_eq!(first(&folder), Ok("x 1.0.0, y 1.0.0".to_owned()));
    let only = Update::Only(["y".to_owned()].into());
    assert_eq!(resolved(&folder, &only), Ok("x 1.0.0, y 1.1.0".to_owned()));
    let precise = |version| resolved(&folder, &Update::Precise("x".to_owned(), Version::new(version)));
    assert_eq!(precise([1, 1, 0]), Ok("x 1.1.0, y 1.0.0".to_owned()));
    assert!(precise([2, 0, 0]).expect_err("out of the range").starts_with("dep::conflict: "));
    assert_eq!(resolved(&folder, &Update::All), Ok("x 1.2.0, y 1.1.0".to_owned()));
    // What does not fit any more moves, and the rest stays.
    ask(&folder, &registry, "x = \"^1.1\"\ny = \"^1\"");
    assert_eq!(first(&folder), Ok("x 1.2.0, y 1.0.0".to_owned()));
}

#[test]
fn a_folder_takes_the_place_of_a_package_of_the_registry() {
    let registry = Registry::new();
    registry.publish("x", "1.0.0", "");
    registry.publish("a", "1.0.0", "x = \"^1\"");
    let folder = project(&registry, "a = \"1\"\nx = { path = \"../x\" }");
    folder.write("x/rt.toml", &manifest("x", "1.5.0", "y = { path = \"../y\" }"));
    folder.write("y/rt.toml", &manifest("y", "0.1.0", ""));
    let lock = folder.session("app").resolved(&Update::Nothing).expect("a lock");
    let sources: Vec<&str> = lock.packages.iter().skip(1).map(|package| package.source.as_str()).collect();
    assert_eq!((versions(&lock).as_str(), sources), ("a 1.0.0, x 1.5.0, y 0.1.0", vec!["path+../x", "path+../y"]));
    folder.write("x/rt.toml", &manifest("x", "2.0.0", ""));
    let found = first(&folder).expect_err("it does not fit");
    assert!(found.contains("  a → x ^1\n") && found.contains("`x` is 2.0.0 in path+../x"), "{found}");
    folder.write("x/rt.toml", &manifest("z", "2.0.0", ""));
    assert!(first(&folder).expect_err("another name").contains("is `z`, not `x`"));
}

#[test]
fn two_places_for_a_name_are_a_conflict_unless_the_project_says_which() {
    let registry = Registry::new();
    let folder = project(&registry, "a = { path = \"../a\" }\nb = { path = \"../b\" }");
    folder.write("a/rt.toml", &manifest("a", "1.0.0", "x = { path = \"../x\" }"));
    folder.write("b/rt.toml", &manifest("b", "1.0.0", "x = { path = \"../other\" }"));
    folder.write("x/rt.toml", &manifest("x", "1.0.0", ""));
    folder.write("other/rt.toml", &manifest("x", "3.0.0", ""));
    let found = first(&folder).expect_err("two places");
    assert_eq!(found, "dep::conflict: `x` comes from two places\n  path+../x\n  path+../other");
    ask(&folder, &registry, "a = { path = \"../a\" }\nb = { path = \"../b\" }\nx = { path = \"../other\" }");
    assert_eq!(first(&folder), Ok("a 1.0.0, b 1.0.0, x 3.0.0".to_owned()));
}

#[test]
fn a_git_package_stays_in_its_commit() {
    let registry = Registry::new();
    let folder = Folder::new(&[("pay/rt.toml", &manifest("pay", "1.0.0", ""))]);
    let one = folder.commit("pay");
    let address = format!("file://{}", folder.0.join("pay").display());
    ask(&folder, &registry, &format!("pay = {{ git = \"{address}\", branch = \"main\" }}"));
    folder.git("pay", &["branch", "--move", "main"]);
    let (lock, _) = folder.session("app").ready().expect("the packages");
    assert_eq!(lock.packages[0].source, format!("git+{address}?branch=main#{one}"));
    folder.write("pay/rt.toml", &manifest("pay", "1.1.0", ""));
    folder.commit("pay");
    assert_eq!(first(&folder), Ok("pay 1.0.0".to_owned()));
    assert_eq!(resolved(&folder, &Update::Only(["pay".to_owned()].into())), Ok("pay 1.1.0".to_owned()));
    folder.write("pay/rt.toml", &manifest("pay", "1.2.0", "x = { path = \"../x\" }"));
    folder.commit("pay");
    assert!(resolved(&folder, &Update::All).expect_err("a path").contains("from a folder that only its author has"));
}

#[test]
fn the_members_of_a_workspace_share_a_lock() {
    let registry = Registry::new();
    for version in ["1.0.0", "2.0.0"] {
        registry.publish("x", version, "");
    }
    let root = "[workspace]\nmembers = [\"m/*\"]\n\n[workspace.dependencies]\nx = \"^1\"\n";
    let folder = Folder::new(&[("rt.toml", &format!("{root}{}", registry.table()))]);
    folder.write("m/a/rt.toml", &manifest("a", "1.0.0", "x = { workspace = true }\nb = { workspace = true }"));
    folder.write("m/b/rt.toml", &manifest("b", "1.0.0", ""));
    let (lock, _) = folder.session("m/a").ready().expect("the packages");
    assert_eq!(versions(&lock), "b 1.0.0, x 1.0.0");
    assert!(folder.0.join("rt.lock").is_file() && !folder.0.join("m/a/rt.lock").exists());
    folder.write("m/b/rt.toml", &manifest("b", "1.0.0", "x = \"^2\""));
    let found = told(&folder.session("m/b").ready().expect_err("two versions"));
    assert!(found.starts_with("dep::conflict: "), "{found}");
    folder.write("m/b/rt.toml", &manifest("b", "1.0.0", "z = { workspace = true }"));
    assert!(told(&folder.session("m/b").ready().expect_err("no z")).contains("neither a member of the workspace"));
    let alone = Folder::new(&[("rt.toml", &manifest("a", "1.0.0", "x = { workspace = true }"))]);
    assert!(told(&alone.session("").ready().expect_err("alone")).contains("is in no workspace"));
}

#[test]
fn another_reference_of_a_git_package_changes_the_lock() {
    let registry = Registry::new();
    registry.publish("pay", "3.0.0", "");
    let folder = Folder::new(&[("pay/rt.toml", &manifest("pay", "1.0.0", ""))]);
    let first = folder.commit("pay");
    folder.git("pay", &["tag", "v1"]);
    folder.write("pay/rt.toml", &manifest("pay", "1.1.0", ""));
    let second = folder.commit("pay");
    folder.git("pay", &["tag", "v2"]);
    let address = format!("file://{}", folder.0.join("pay").display());
    let locked = |needs: &str| {
        ask(&folder, &registry, needs);
        let (lock, _) = folder.session("app").ready().expect("the packages");
        lock.packages[0].source.clone()
    };
    let tag = |tag: &str| format!("pay = {{ git = \"{address}\", tag = \"{tag}\" }}");
    assert_eq!(locked(&tag("v1")), format!("git+{address}?tag=v1#{first}"));
    assert_eq!(locked(&tag("v2")), format!("git+{address}?tag=v2#{second}"));
    assert_eq!(locked("pay = \"3\""), format!("registry+{}", registry.address));
    assert_eq!(locked(&tag("v1")), format!("git+{address}?tag=v1#{first}"));
}

#[test]
fn a_package_that_two_registries_would_give_is_chosen_by_the_project() {
    let (registry, other) = (Registry::new(), Registry::new());
    registry.publish("a", "1.0.0", "x = \"^1\"");
    registry.publish("x", "1.0.0", "");
    other.publish("b", "1.0.0", "x = \"^1\"");
    other.publish("x", "1.5.0", "");
    let needs = "a = \"1\"\nb = { version = \"1\", registry = \"other\" }";
    let folder = Folder::new(&[]);
    let write = |needs: &str| {
        let text = format!("{}{}other = \"{}\"\n", manifest("app", "1.0.0", needs), registry.table(), other.address);
        folder.write("app/rt.toml", &text);
    };
    write(needs);
    let places = format!("registry+{}\n  registry+{}", registry.address, other.address);
    let told = first(&folder).expect_err("two registries");
    assert_eq!(told, format!("dep::conflict: `x` comes from two places\n  {places}"));
    write(&format!("{needs}\nx = {{ version = \"1\", registry = \"other\" }}"));
    assert_eq!(first(&folder), Ok("a 1.0.0, b 1.0.0, x 1.5.0".to_owned()));
}
