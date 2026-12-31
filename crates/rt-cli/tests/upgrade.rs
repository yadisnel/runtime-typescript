//! `rt upgrade` as a person runs it. The keys that sign the releases are in the program, so the upgrades that
//! end well are in the tests of `rt-pkg`, which bring their own.

mod support;

use std::fs;
use std::os::unix::fs::symlink;
use std::process::Command;
use std::sync::{Arc, Mutex};

use rt_pkg_test::serve;
use support::{Project, Ran};

/// The place of `install.sh`, with these versions and the first one in use. Each one is the program of the tests.
fn installed(versions: &[&str]) -> Project {
    let home = Project::new(&[("bin/keep", "")]);
    for version in versions {
        let program = home.0.join(version).join("bin/rt");
        fs::create_dir_all(program.parent().expect("a folder")).expect("the folder");
        if fs::hard_link(env!("CARGO_BIN_EXE_rt"), &program).is_err() {
            fs::copy(env!("CARGO_BIN_EXE_rt"), &program).expect("the program");
        }
    }
    symlink(format!("../{}/bin/rt", versions[0]), home.0.join("bin/rt")).expect("the link");
    home
}

/// Runs the version in use, with the releases at `place`.
fn rt(home: &Project, place: &str, line: &str) -> Ran {
    // The program of the version, because a hard link has more than one name.
    let used = home.0.join("bin").join(fs::read_link(home.0.join("bin/rt")).expect("the link"));
    let mut command = Command::new(used.canonicalize().expect("the program"));
    command.args(line.split_whitespace()).env("RT_RELEASES", place);
    Ran::of(&command.output().expect("rt runs"))
}

const NOWHERE: &str = "http://127.0.0.1:1";

#[test]
fn what_is_not_an_upgrade_is_an_error_of_use() {
    let home = installed(&["1.0.0"]);
    for (options, wrong) in [
        ("--rollback --version 1.2.3", "`--rollback` goes without other options"),
        ("--rollback --channel stable", "`--rollback` goes without other options"),
        ("--reinstall --rollback", "`--rollback` goes without other options"),
        ("--reinstall --version 1.2.3", "`--reinstall` goes without other options"),
        ("--reinstall --channel stable", "`--reinstall` goes without other options"),
        ("--version 1.2.3 --channel nightly", "`--version` and `--channel` do not go together"),
        ("--version last", "`last` is not a version: it is written like `1.2.3`"),
        ("--channel beta", "`--channel` is one of stable, nightly, not `beta`"),
    ] {
        let ran = rt(&home, NOWHERE, &format!("upgrade {options}"));
        assert_eq!(ran, Ran::new(2, "", &format!("error: {wrong}\n\nSee `rt help upgrade`.\n")), "{options}");
    }
}

#[test]
fn a_version_that_is_here_needs_no_network_and_a_rollback_goes_back() {
    let home = installed(&["1.0.0", "1.1.0"]);
    let link = || fs::read_link(home.0.join("bin/rt")).expect("the link").display().to_string();
    let nothing = rt(&home, NOWHERE, "upgrade --rollback");
    assert_eq!(nothing, Ran::new(1, "", "error: there is no version to go back to\n"));
    let used = "rt 1.1.0 is in use; `rt upgrade --rollback` goes back to 1.0.0\n";
    // `--offline` stops only what has to be downloaded.
    assert_eq!(rt(&home, NOWHERE, "upgrade --offline --version 1.1.0"), Ran::new(0, used, ""));
    assert_eq!(link(), "../1.1.0/bin/rt");
    let same = rt(&home, NOWHERE, "upgrade --version 1.1.0");
    assert_eq!(same, Ran::new(0, "rt 1.1.0 is the version in use\n", ""));
    assert_eq!(rt(&home, NOWHERE, "upgrade --rollback --quiet"), Ran::new(0, "", ""));
    assert_eq!(link(), "../1.0.0/bin/rt");
}

#[test]
fn an_upgrade_that_fails_leaves_the_version_in_use() {
    let home = installed(&["1.0.0"]);
    let offline = rt(&home, NOWHERE, "upgrade --offline");
    let why = "error: a release is downloaded, and the command runs without a network\n";
    assert_eq!(offline, Ran::new(3, "", why));
    assert_eq!(rt(&home, NOWHERE, "upgrade --offline --reinstall"), Ran::new(3, "", why));
    let unreachable = rt(&home, NOWHERE, "upgrade");
    assert_eq!((unreachable.code, unreachable.out.as_str()), (3, ""), "{}", unreachable.err);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&asked);
    let place = serve(move |request| {
        seen.lock().expect("the paths").push(request.line.split(' ').nth(1).unwrap_or_default().to_owned());
        (404, Vec::new(), Vec::new())
    });
    let none = "error: there is no release in the channel\n";
    assert_eq!(rt(&home, &place, "upgrade"), Ran::new(1, "", none));
    assert_eq!(rt(&home, &format!("{place}/"), "upgrade --channel nightly"), Ran::new(1, "", none));
    assert_eq!(rt(&home, &place, "upgrade --version 9.0.0"), Ran::new(1, "", "error: there is no release 9.0.0\n"));
    assert_eq!(rt(&home, &place, "upgrade --reinstall"), Ran::new(1, "", "error: there is no release 1.0.0\n"));
    let paths = ["/latest/download/", "/download/nightly/", "/download/v9.0.0/", "/download/v1.0.0/"]
        .map(|at| format!("{at}manifest.json"));
    assert_eq!(*asked.lock().expect("the paths"), paths);
    // A manifest that nobody signed.
    let unsigned = serve(|_| (200, Vec::new(), b"{}".to_vec()));
    let ran = rt(&home, &unsigned, "upgrade");
    assert_eq!((ran.code, ran.out.as_str()), (1, ""), "{}", ran.err);
    assert_eq!(fs::read_link(home.0.join("bin/rt")).expect("the link").to_str(), Some("../1.0.0/bin/rt"));
}

#[test]
fn an_rt_from_another_place_does_not_change_itself() {
    let project = Project::app(&[]);
    let ran = project.rt("upgrade");
    assert_eq!(ran.code, 1);
    assert!(ran.err.ends_with("was not installed by `install.sh`, so rt cannot change its version\n"), "{}", ran.err);
}
