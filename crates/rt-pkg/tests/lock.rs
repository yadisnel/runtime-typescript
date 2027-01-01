//! `rt.lock`: what it holds, how it is written and what is wrong with one that somebody edited.

use std::path::PathBuf;

use rt_pkg::lock::{Crate, Lock, Package, parse};
use rt_pkg::trouble::Trouble;

fn sum(digit: char) -> String {
    format!("sha256:{}", digit.to_string().repeat(64))
}

fn package(name: &str, source: &str, dependencies: &[&str]) -> Package {
    Package {
        name: name.to_owned(),
        version: "1.2.0".to_owned(),
        source: source.to_owned(),
        checksum: (!source.starts_with("path+")).then(|| sum('a')),
        signer: source.starts_with("registry+").then(|| "ed25519:0123456789abcdef0123456789abcdef".to_owned()),
        is_proven: source.starts_with("registry+"),
        dependencies: dependencies.iter().map(|&name| name.to_owned()).collect(),
    }
}

fn lock() -> Lock {
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let one = |version: &str| Crate { name: "image".to_owned(), version: version.to_owned(), checksum: sum('0') };
    Lock {
        packages: vec![
            package("@a/dates", "registry+https://registry.example", &[]),
            package("@a/pay", &format!("git+https://git.example/pay#{commit}"), &["@a/dates", "ui"]),
            package("ui", "path+../ui", &["@a/dates"]),
        ],
        crates: vec![one("0.4.0"), one("0.5.0")],
    }
}

/// The messages of a wrong lock, with the line of each.
fn wrong(text: &str) -> Vec<String> {
    let found = parse(text, 0).expect_err("a wrong lock");
    let line = |d: &rtc_diag::Diagnostic| {
        let start = d.primary.as_ref().expect("a place").span.start as usize;
        text[..start].matches('\n').count() + 1
    };
    assert!(found.iter().all(|d| d.code == "project::lock"));
    found.iter().map(|d| format!("{}: {}", line(d), d.message)).collect()
}

#[test]
fn what_is_written_is_read_the_same() {
    let text = lock().text();
    let start = "# Written by rt. Do not edit it by hand.\nversion = 1\n\n[[package]]\nname = \"@a/dates\"\nversion = \"1.2.0\"\n";
    assert!(text.starts_with(start), "{text}");
    assert_eq!(parse(&text, 0).expect("a right lock"), lock());
    assert_eq!(parse(&Lock::default().text(), 0).expect("an empty lock"), Lock::default());
}

#[test]
fn the_order_of_the_resolver_does_not_change_the_text() {
    let mut other = lock();
    other.packages.reverse();
    other.crates.reverse();
    other.packages[1].dependencies.reverse();
    assert_eq!(other.text(), lock().text());
}

#[test]
fn a_text_with_quotes_stays_inside_them() {
    let mut odd = lock();
    odd.packages[2].source = "path+../a\"b\\c\n".to_owned();
    assert_eq!(parse(&odd.text(), 0).expect("a right lock"), odd);
}

#[test]
fn the_format_is_checked() {
    assert_eq!(wrong(""), ["1: the file has no `version`"]);
    assert_eq!(wrong("version = \"1\""), ["1: `version` is 1"]);
    assert_eq!(wrong("version = 0"), ["1: `version` is 1"]);
    let newer = "version = 2\n[[module]]\n";
    assert_eq!(wrong(newer), ["1: the file has the format 2, and this version of rt reads 1"]);
    assert_eq!(wrong("version = 1\nother = 2"), ["2: the file has no key `other`"]);
    assert_eq!(wrong("version = 1\npackage = 2"), ["2: `package` is a list of tables: `[[package]]`"]);
    assert_eq!(wrong("version = 1\ncrate = [2]"), ["2: `[[crate]]` is a table"]);
    let conflict = lock().text().replace("[[crate]]", "<<<<<<< ours\n[[crate]]");
    assert!(!wrong(&conflict).is_empty());
}

#[test]
fn each_value_has_its_form() {
    let text = lock().text();
    let with = |from: &str, to: &str| wrong(&text.replacen(from, to, 1));
    assert_eq!(with("name = \"@a/dates\"", "name = \"\""), ["5: `name` is the name of a package"]);
    assert_eq!(with("version = \"1.2.0\"", "version = \"1.2\""), ["6: `version` is a version, as in \"1.0.0\""]);
    let source = "7: `source` is `registry+`, `git+` or `path+` and an address";
    for wrong in ["https://a", "svn+https://a", "git+https://a", "git+https://a#main", "registry+"] {
        assert_eq!(with("registry+https://registry.example", wrong), [source], "{wrong}");
    }
    let checksum = "8: `checksum` is `sha256:` and 64 hexadecimal digits";
    for wrong in ["sha256:aa".to_owned(), sum('A'), sum('a').replace("256", "512")] {
        assert_eq!(with(&sum('a'), &wrong), [checksum], "{wrong}");
    }
    assert_eq!(with(&format!("checksum = \"{}\"\n", sum('a')), ""), ["4: this table has no `checksum`"]);
    let signer = "9: `signer` is `ed25519:` and 32 hexadecimal digits";
    assert_eq!(with("\"ed25519:0123", "\"ed25519:"), [signer]);
    let provenance = "10: `provenance` is \"verified\", or it is absent";
    assert_eq!(with("provenance = \"verified\"", "provenance = \"unverified\""), [provenance]);
    assert_eq!(with("dependencies = []", "dependencies = [1]"), ["11: `dependencies` is a list of names"]);
    assert_eq!(with("dependencies = []", "dependencies = 1"), ["11: `dependencies` is a list of names"]);
    assert_eq!(with("dependencies = []\n", ""), ["4: this table has no `dependencies`"]);
    assert_eq!(with("dependencies = []", "dependencies = []\nsize = 1"), ["12: `[[package]]` has no key `size`"]);
}

#[test]
fn a_package_is_once_and_its_dependencies_are_there() {
    let mut twice = lock();
    let mut again = twice.packages[0].clone();
    again.version = "2.0.0".to_owned();
    twice.packages.push(again);
    assert_eq!(wrong(&twice.text()), ["13: `@a/dates` is twice in the file"]);
    let mut missing = lock();
    missing.packages.remove(0);
    let expected = [
        "4: `@a/pay` needs `@a/dates`, which is not in the file",
        "11: `ui` needs `@a/dates`, which is not in the file",
    ];
    assert_eq!(wrong(&missing.text()), expected);
    let text = lock().text().replace("0.5.0", "0.4.0");
    assert_eq!(wrong(&text), ["31: the crate `image` 0.4.0 is twice in the file"]);
}

#[test]
fn the_file_is_replaced_whole() {
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lock");
    // What a run that failed left.
    let _ = std::fs::remove_dir_all(&base);
    let folder = base.as_path();
    std::fs::create_dir(folder).expect("the folder");
    std::fs::write(folder.join("rt.lock"), "old").expect("the file");
    assert!(matches!(Lock::read(folder), Err(Trouble::Wrong(report, _)) if report.errors > 0));
    lock().write(folder).expect("written");
    assert_eq!(Lock::read(folder).expect("read"), Some(lock()));
    let files: Vec<_> = std::fs::read_dir(folder).expect("the folder").flatten().map(|e| e.file_name()).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(lock().write(&folder.join("none")).is_err());
    assert_eq!(Lock::read(&folder.join("none")).expect("no file"), None);
    std::fs::create_dir(folder.join("sub"))
        .and_then(|()| std::fs::create_dir(folder.join("sub/rt.lock")))
        .expect("made");
    assert!(matches!(Lock::read(&folder.join("sub")), Err(Trouble::Missing(_))));
}

#[test]
fn a_branch_may_have_the_sign_that_comes_before_the_commit() {
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let source = format!("git+https://git.example/pay?branch=fix#12#{commit}");
    let lock = Lock { packages: vec![package("pay", &source, &[])], crates: Vec::new() };
    assert_eq!(parse(&lock.text(), 0).expect("a right lock"), lock);
}
