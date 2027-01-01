//! The members of a workspace.

use rt_pkg::manifest::Local;
use rt_pkg::workspace::{Workspace, relative};

use rt_pkg_test::{Folder, manifest, told};

const ROOT: &str = "[workspace]\nmembers = [\"modules/*\", \"apps/**\"]\nexclude = [\"modules/old\"]\n\
                    default-members = [\"apps/*\"]\n\n[workspace.dependencies]\ndates = \"^1\"\n";

fn shop() -> Folder {
    let folder = Folder::new(&[("rt.toml", ROOT), ("modules/none/a.ts", ""), ("apps/target/rt.toml", "[")]);
    for (path, name) in [("modules/b", "b"), ("modules/a", "a"), ("modules/old", "old"), ("apps/web/shop", "shop")] {
        folder.write(&format!("{path}/rt.toml"), &manifest(name, "1.0.0", ""));
    }
    folder.write("apps/tool/rt.toml", &manifest("tool", "1.0.0", ""));
    folder
}

#[test]
fn a_workspace_is_found_from_each_member() {
    let folder = shop();
    for from in ["", "modules/a", "apps/web/shop"] {
        let found = Workspace::find(&folder.0.join(from)).expect("no trouble").expect("a workspace");
        let paths: Vec<String> = found.members.iter().map(|member| found.path(member)).collect();
        assert_eq!(paths, ["apps/tool", "apps/web/shop", "modules/a", "modules/b"], "{from}");
        assert_eq!(found.root.folder, folder.0);
    }
    assert!(Workspace::find(&folder.0.join("modules/old")).expect("no trouble").is_none());
    assert!(Workspace::find(&folder.0.join("nowhere")).is_ok_and(|found| found.is_none()));
}

#[test]
fn a_workspace_has_shared_versions_and_usual_members() {
    let folder = shop();
    let found = Workspace::find(&folder.0).expect("no trouble").expect("a workspace");
    assert_eq!(found.shared("dates").map(|wanted| wanted.requirement.text.as_str()), Some("^1"));
    assert!(found.shared("a").is_none() && found.member("a").is_some() && found.member("old").is_none());
    let usual: Vec<&str> = found.usual().into_iter().map(Local::name).collect();
    assert_eq!(usual, ["tool"]);
}

#[test]
fn a_root_may_be_a_member_too() {
    let folder =
        Folder::new(&[("rt.toml", &format!("{}\n[workspace]\nmembers = [\"b\"]\n", manifest("a", "1.0.0", "")))]);
    folder.write("b/rt.toml", &manifest("b", "1.0.0", ""));
    let found = Workspace::find(&folder.0).expect("no trouble").expect("a workspace");
    let names: Vec<&str> = found.usual().into_iter().map(Local::name).collect();
    assert_eq!((names, found.path(&found.members[0])), (vec!["a", "b"], ".".to_owned()));
}

#[test]
fn two_members_with_a_name_and_a_wrong_member_are_told() {
    let folder = shop();
    folder.write("modules/b/rt.toml", &manifest("a", "1.0.0", ""));
    let found = told(&Workspace::find(&folder.0).expect_err("two"));
    assert!(found.starts_with("two members are called `a`: "), "{found}");
    folder.write("modules/b/rt.toml", "[");
    assert!(told(&Workspace::find(&folder.0).expect_err("wrong")).starts_with("project::manifest: "));
}

#[test]
fn a_path_goes_from_one_folder_to_another() {
    let path = |from: &str, to: &str| relative(from.as_ref(), to.as_ref()).expect("a path");
    assert_eq!(path("/a/b", "/a/b"), ".");
    assert_eq!(path("/a/b", "/a/c/d"), "../c/d");
    assert_eq!(path("/a", "/a/c"), "c");
}

#[test]
fn a_pattern_of_any_depth_follows_no_link() {
    let folder = shop();
    std::os::unix::fs::symlink("..", folder.0.join("apps/web/up")).expect("a link");
    let found = Workspace::find(&folder.0).map_err(|trouble| told(&trouble)).expect("no trouble").expect("a workspace");
    let paths: Vec<String> = found.members.iter().map(|member| found.path(member)).collect();
    assert_eq!(paths, ["apps/tool", "apps/web/shop", "modules/a", "modules/b"]);
}

#[test]
fn a_change_of_a_folder_that_is_no_member_affects_those_that_need_it() {
    let folder = shop();
    folder.write("modules/a/rt.toml", &manifest("a", "1.0.0", "one = { path = \"../../libs/one\" }"));
    folder.write("libs/one/rt.toml", &manifest("one", "1.0.0", "two = { path = \"../two\" }"));
    folder.write("libs/two/rt.toml", &manifest("two", "1.0.0", ""));
    folder.write("modules/b/rt.toml", &manifest("b", "1.0.0", "a = { workspace = true }"));
    let found = Workspace::find(&folder.0).expect("no trouble").expect("a workspace");
    let affected = |path: &str| {
        let members = found.affected(&[folder.0.join(path)]).expect("no trouble");
        members.into_iter().map(Local::name).collect::<Vec<_>>()
    };
    assert_eq!(affected("libs/two/src/mod.ts"), ["a", "b"]);
    assert_eq!(affected("libs/three/src/mod.ts"), Vec::<&str>::new());
    assert_eq!(affected("modules/b/src/mod.ts"), ["b"]);
}

#[test]
fn a_change_of_a_folder_out_of_the_workspace_affects_those_that_need_it() {
    let folder = Folder::new(&[("lib/rt.toml", &manifest("lib", "1.0.0", "")), ("lib/src/mod.ts", "export {};\n")]);
    folder.write(
        "all/rt.toml",
        "[workspace]\nmembers = [\"*\"]\n\n[workspace.dependencies]\nlib = { path = \"../lib\" }\n",
    );
    folder.write("all/a/rt.toml", &manifest("a", "1.0.0", "lib = { workspace = true }"));
    folder.write("all/b/rt.toml", &manifest("b", "1.0.0", ""));
    folder.commit(".");
    let found = Workspace::find(&folder.0.join("all")).expect("no trouble").expect("a workspace");
    let affected = || {
        let members = found.affected_since("HEAD").expect("no trouble");
        members.into_iter().map(Local::name).collect::<Vec<_>>()
    };
    assert_eq!(affected(), Vec::<&str>::new());
    folder.write("lib/src/mod.ts", "export const n = 1;\n");
    assert_eq!(affected(), ["a"]);
}
