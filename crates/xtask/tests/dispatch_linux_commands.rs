//! The dispatch of the commands that need Linux programs (003 FR-027): `strict-suite`
//! and `test262` read their arguments, find the suite, and on another host run themselves inside Linux through
//! `scripts/test-linux.sh`, here a script that records its arguments and ends with the code in the file `code`.

use std::path::{Path, PathBuf};

use xtask::gates::System;
use xtask::{Error, run_in};

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rt-dispatch-linux-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
    std::fs::write(path, text).expect("write");
}

/// A repository root whose `scripts/test-linux.sh` records its arguments in `linux-args` and exits with `code`.
fn root(tag: &str) -> PathBuf {
    let root = temp(tag);
    write(
        &root.join("scripts/test-linux.sh"),
        "#!/bin/bash\necho \"$@\" > linux-args\nexit $(cat code 2>/dev/null || echo 0)\n",
    );
    write(&root.join("Cargo.toml"), "[workspace]\n");
    root
}

fn run(root: &Path, args: &[&str]) -> Result<(), Error> {
    run_in(root, &mut System, &args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>())
}

#[test]
fn strict_suite_reads_its_options_and_finds_the_suite() {
    let root = root("strict");
    assert!(matches!(run(&root, &["strict-suite", "--row"]), Err(Error::Usage(_))));
    assert_eq!(run(&root, &["strict-suite"]), Ok(()), "no suite yet");
    std::fs::create_dir_all(root.join("crates/rtc-tests/strict")).expect("folder");
    if !cfg!(target_os = "linux") {
        assert_eq!(run(&root, &["strict-suite", "--release"]), Ok(()));
        let args = std::fs::read_to_string(root.join("linux-args")).expect("ran in Linux");
        assert_eq!(args.trim(), "-- cargo xtask strict-suite --release");
        write(&root.join("code"), "1");
        assert!(matches!(run(&root, &["strict-suite"]), Err(Error::Failed(_))));
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_conformance_suites_read_their_options_and_run_in_linux() {
    for suite in ["test262", "wpt"] {
        let root = root(suite);
        assert!(matches!(run(&root, &[suite, "--all"]), Err(Error::Usage(_))));
        std::fs::create_dir_all(root.join(xtask::test262::FOLDER)).expect("the folder of the suite");
        if !cfg!(target_os = "linux") {
            assert_eq!(run(&root, &[suite, "--filter", "Array"]), Ok(()));
            let args = std::fs::read_to_string(root.join("linux-args")).expect("ran in Linux");
            assert_eq!(args.trim(), format!("-- cargo xtask {suite} --filter Array"));
            write(&root.join("code"), "1");
            assert!(matches!(run(&root, &[suite]), Err(Error::Failed(_))));
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
