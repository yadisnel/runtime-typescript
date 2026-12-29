//! The settings file as JSON.

use std::path::{Path, PathBuf};

use rt_std_cli::settings::{Settings, Snapshots, of_file, of_text};

fn json(text: &str) -> String {
    match of_text(text) {
        Settings::Json(json) => json,
        other => panic!("{other:?}"),
    }
}

fn wrong(text: &str) -> String {
    match of_text(text) {
        Settings::Wrong(problems) => problems,
        other => panic!("{other:?}"),
    }
}

/// A file of this process in the folder of the build.
fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}.toml", std::process::id()))
}

#[test]
fn every_kind_of_value_has_its_json() {
    let text = "name = \"a \\\"b\\\"\"\nport = 8080\nrate = 0.5\nwhole = 2.0\non = true\nday = 2026-12-29\n\
                tags = [\"x\", 1]\n[database]\nurl = \"u\"\npool.max = -4\n[[jobs]]\nid = 1\n[[jobs]]\n";
    assert_eq!(
        json(text),
        r#"{"name":"a \"b\"","port":8080,"rate":0.5,"whole":2,"on":true,"day":"2026-12-29","tags":["x",1],"database":{"url":"u","pool":{"max":-4}},"jobs":[{"id":1},{}]}"#
    );
    assert_eq!(json(""), "{}");
}

#[test]
fn a_number_that_json_would_change_is_refused() {
    assert_eq!(json("a = 9007199254740991\nb = -9007199254740991"), r#"{"a":9007199254740991,"b":-9007199254740991}"#);
    assert_eq!(
        wrong("a = 1\nb = [9007199254740992, inf]\n[c]\nd = nan"),
        "2:6: the integer 9007199254740992 has more than 53 bits; write it as a string\n\
         2:24: the number is not finite\n4:5: the number is not finite"
    );
}

#[test]
fn a_document_that_is_wrong_says_where() {
    let problems = wrong("a = 1\nñ = \n");
    assert!(problems.starts_with("2:"), "{problems}");
    assert!(wrong("a = 1\na = 2\n").starts_with("2:1: "));
}

#[test]
fn a_file_that_is_not_there_is_no_problem() {
    assert_eq!(of_file(&file("gone")), Settings::Missing);
    let folder = of_file(Path::new(env!("CARGO_TARGET_TMPDIR")));
    assert!(
        matches!(&folder, Settings::Wrong(problem) if problem.starts_with("the file cannot be read: ")),
        "{folder:?}"
    );
}

#[test]
fn the_cores_see_the_same_text_until_the_next_reload() {
    let path = file("shared");
    let name = path.to_str().expect("a path in UTF-8");
    let json = |text: &str| Settings::Json(text.to_owned());
    let files = Snapshots::default();
    std::fs::write(&path, "a = 1").expect("a file");
    assert_eq!(files.read(name, 0), json(r#"{"a":1}"#));
    std::fs::write(&path, "a = 2").expect("a file");
    assert_eq!(files.read(name, 0), json(r#"{"a":1}"#));
    assert_eq!(files.read(name, 2), json(r#"{"a":2}"#));
    std::fs::remove_file(&path).expect("the file");
    assert_eq!(files.read(name, 1), json(r#"{"a":2}"#), "a core that comes late");
    assert_eq!(files.read(name, 3), Settings::Missing);
}
