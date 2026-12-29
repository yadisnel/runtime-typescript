//! The patterns of `[comptime] read` (015 FR-004).

use rtc_comptime::declared::{is_declared, is_listed, names};

fn declares(pattern: &str, path: &str) -> bool {
    is_declared(&[pattern.to_owned()], path)
}

fn lists(pattern: &str, path: &str) -> bool {
    is_listed(&[pattern.to_owned()], path)
}

#[test]
fn a_pattern_declares_the_files_that_it_names() {
    for (pattern, path) in [
        ("words.txt", "words.txt"),
        ("words.txt", "./words.txt"),
        ("content/*.md", "content/a.md"),
        ("content/*.md", "content//b.c.md"),
        ("content/**", "content/a.md"),
        ("content/**", "content/deep/er/a.md"),
        ("content/**/*.md", "content/a.md"),
        ("content/**/*.md", "content/deep/er/a.md"),
        ("**/a?c", "x/abc"),
        ("*a*b*", "xaxxbxab"),
        (".env", ".env"),
        ("ñ?.txt", "ñé.txt"),
    ] {
        assert!(declares(pattern, path), "{pattern} {path}");
    }
}

#[test]
fn a_pattern_declares_nothing_else() {
    for (pattern, path) in [
        ("words.txt", "words.txt.old"),
        ("words.txt", "deep/words.txt"),
        ("content/*.md", "content/deep/a.md"),
        ("content/**/*.md", "content/deep/a.txt"),
        ("content/**", "contents/a.md"),
        ("content/**", "content/../rt.toml"),
        ("content/**", "content/.secret"),
        ("content/**", "content/.git/config"),
        ("*", ".env"),
        ("**", "/etc/passwd"),
        ("../**", "../other/a"),
        ("/etc/*", "/etc/passwd"),
        ("/etc/*", "etc/passwd"),
        ("a?c", "ac"),
        ("**", ""),
        ("", "a"),
    ] {
        assert!(!declares(pattern, path), "{pattern} {path}");
    }
    assert!(!is_declared(&[], "a"));
}

#[test]
fn a_folder_is_listed_when_something_in_it_can_be_declared() {
    for (pattern, path) in [
        ("content/*.md", "content"),
        ("content/*.md", ""),
        ("content/*.md", "."),
        ("content/**", "content/deep"),
        ("a/**/b/c", "a/x/y/b"),
        ("a/*", "a/x"),
    ] {
        assert!(lists(pattern, path), "{pattern} {path}");
    }
    for (pattern, path) in
        [("content/*.md", "other"), ("content/*.md", "content/deep/er"), ("a/**", "a/.git"), ("a/**", "..")]
    {
        assert!(!lists(pattern, path), "{pattern} {path}");
    }
    assert!(!is_listed(&[], ""));
}

#[test]
fn the_names_of_a_path_are_those_inside_the_folder() {
    assert_eq!(names("a//./b/"), Some(vec!["a", "b"]));
    assert_eq!(names("."), Some(Vec::new()));
    for path in ["/a", "a/..", "../a", "a\0b"] {
        assert_eq!(names(path), None, "{path:?}");
    }
}
