//! `rt clean` and `rt completions` (040 FR-001, 018 FR-006).

mod support;

use std::process::Command;

use rt_cli::commands::COMMANDS;
use support::{Project, Ran};

#[test]
fn clean_removes_the_cache_of_the_project_only() {
    let project = Project::app(&[(".rt/cache/a/b", "12345"), (".rt/types/rt/x.d.ts", ""), ("user-cache/rt/c", "123")]);
    assert_eq!(project.rt("clean"), Ran::new(0, "", "removed `.rt/cache`: 5 bytes\n"));
    assert!(!project.0.join(".rt/cache").exists() && project.0.join(".rt/types/rt/x.d.ts").exists());
    assert!(project.0.join("user-cache/rt/c").exists());
    assert_eq!(project.rt("clean"), Ran::new(0, "", "nothing to remove\n"));
}

#[test]
fn clean_global_removes_the_cache_of_the_user() {
    let project = Project::new(&[("user-cache/rt/c", "123"), ("user-cache/other", "")]);
    let shown = project.0.join("user-cache/rt");
    let expected = format!("removed `{}`: 3 bytes\n", shown.display());
    assert_eq!(project.rt("clean --global"), Ran::new(0, "", &expected), "it needs no project");
    assert!(!shown.exists() && project.0.join("user-cache/other").exists());
}

#[test]
fn clean_does_not_follow_a_link() {
    let project = Project::app(&[("mine/file", "1"), (".rt/keep", "")]);
    std::os::unix::fs::symlink("../mine", project.0.join(".rt/cache")).expect("a link");
    assert_eq!(project.rt("clean").code, 0);
    assert!(project.0.join("mine/file").exists() && project.0.join(".rt/cache").symlink_metadata().is_err());
}

#[test]
fn completions_name_every_command_and_option() {
    let project = Project::new(&[("keep", "")]);
    for shell in ["bash", "zsh", "fish"] {
        let ran = project.rt(&format!("completions {shell}"));
        assert_eq!((ran.code, ran.err.as_str()), (0, ""));
        for spec in COMMANDS {
            assert!(ran.out.contains(spec.name), "{shell}: {}", spec.name);
            for option in spec.options {
                assert!(ran.out.contains(option.name.trim_start_matches('-')), "{shell}: {}", option.name);
            }
        }
    }
    assert_eq!(project.rt("completions").code, 2);
    assert_eq!(project.rt("completions sh").code, 2);
}

/// The words that `bash` offers for a line whose last word is being written.
fn offered(script: &str, line: &str) -> Vec<String> {
    let words: Vec<String> = line.split(' ').map(|word| format!("'{word}'")).collect();
    let run = format!(
        "{script}\nCOMP_WORDS=({})\nCOMP_CWORD={}\n_rt\nprintf '%s\\n' \"${{COMPREPLY[@]}}\"",
        words.join(" "),
        words.len() - 1
    );
    let output = Command::new("bash").args(["--norc", "-c", &run]).output().expect("bash runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    text.lines().filter(|word| !word.is_empty()).map(str::to_owned).collect()
}

#[test]
fn bash_offers_commands_options_and_values() {
    let script = Project::new(&[("keep", "")]).rt("completions bash").out;
    assert_eq!(offered(&script, "rt che"), ["check"]);
    assert_eq!(offered(&script, "rt check --de"), ["--deny-warnings"]);
    assert_eq!(offered(&script, "rt check --format s"), ["sarif"]);
    assert_eq!(offered(&script, "rt --color never cl"), ["clean"]);
    assert_eq!(offered(&script, "rt check --global"), Vec::<String>::new());
}
