//! `rt clean`, `rt completions`, `rt info` and `rt doctor`.

mod own_rt;
mod support;

use std::process::Command;

use rt_cli::commands::COMMANDS;
use support::{MANIFEST, Project, Ran};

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

#[test]
fn info_describes_the_toolchain_and_the_project() {
    let project = Project::app(&[("user-cache/rt/c", "123"), (".rt/cache/a", "12345")]);
    let more = "[server]\nport = 8080\n[database]\nurl = \"postgres://me:secret@host/db\"\n[log]\nredact = [\"a\"]\n\
        [tls]\nca_account = \"kid\"\nca_account_key = \"the secret\"\n\
        [telemetry]\nsampler = \"never\"\notlp_endpoint = \"https://a.example/secret\"\n\
        [cache]\ncdn_purge = \"https://a.example/secret\"\n[dependencies]\n\"@a/b\" = { path = \"b\" }\n";
    project.write("rt.toml", format!("{MANIFEST}{more}").as_bytes());
    let ran = project.rt("info");
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
    let expected = [
        &format!("  ABI         {}\n", rt_abi::ABI_VERSION),
        "  user cache  3 bytes\n",
        "\napp 1.0.0\n",
        "  cache       5 bytes\n",
        "  server.port = 8080\n",
        "  database.url = (hidden)\n",
        "  log.redact = [\"a\"]\n",
        "  tls.ca_account = \"kid\"\n",
        "  tls.ca_account_key = (hidden)\n",
        "  telemetry.sampler = \"never\"\n",
        "  telemetry.otlp_endpoint = (hidden)\n",
        "  cache.cdn_purge = (hidden)\n",
        "  dependencies.\"@a/b\".path = \"b\"\n",
        "  server.hostname = \"0.0.0.0\"  (default)\n",
        "  shutdown.drain = \"30s\"  (default)\n",
    ];
    for part in expected {
        assert!(ran.out.contains(part), "{part}: {}", ran.out);
    }
    let json = project.rt("info --json");
    assert_eq!(json.out.lines().count(), 1);
    let value = rt_json_core::parse(json.out.as_bytes()).expect("JSON");
    assert_eq!(value.get("userCacheBytes").and_then(rt_json_core::Value::as_u64), Some(3));
    let found = value.get("project").expect("the project");
    assert_eq!(found.get("name").and_then(rt_json_core::Value::as_str), Some("app"));
    assert!(!ran.out.contains("secret") && !json.out.contains("secret"));
}

#[test]
fn a_member_of_a_workspace_has_the_cache_of_its_workspace() {
    let member = MANIFEST.replace("app", "member");
    let files =
        [("rt.toml", "[workspace]\nmembers = [\"member\"]\n"), ("member/rt.toml", &*member), (".rt/cache/a", "12345")];
    let ran = Project::new(&files).rt_in("member", "info");
    assert!(ran.out.contains("  cache       5 bytes\n"), "{ran:?}");
    let root = Project::new(&files).rt("info");
    assert!(root.out.contains("\n\nworkspace\n  folder "), "{root:?}");
}

#[test]
fn info_works_outside_a_project_and_not_in_a_wrong_one() {
    let project = Project::new(&[("empty/keep", ""), ("wrong/rt.toml", "[package]\n")]);
    let outside = project.rt_in("empty", "info");
    assert!(outside.code == 0 && !outside.out.contains("Configuration"), "{outside:?}");
    assert!(project.rt_in("empty", "info --json").out.ends_with("\"project\":null}\n"));
    assert_eq!(project.rt_in("wrong", "info").code, 78);
    assert_eq!(project.rt("info --manifest-path none.toml").code, 78);
}

#[test]
fn doctor_ends_in_an_environment_error_when_the_toolchain_is_not_whole() {
    let project = Project::app(&[("toolchain/bin/keep", "")]);
    // The folder of the build may have a standard library beside `rt`.
    own_rt::put(&project.0.join("toolchain/bin/rt"));
    let ran = project.rt("doctor");
    assert_eq!((ran.code, ran.err.as_str()), (3, ""));
    let line = "error    the toolchain has no standard library in `";
    let fix = "`\n         fix: install rt again with `rt upgrade --reinstall`\n";
    assert!(ran.out.contains(line) && ran.out.contains(fix), "{}", ran.out);
    let quiet = project.rt("doctor --quiet");
    assert!(
        quiet.out.lines().all(|line| line.starts_with("error") || line.starts_with("         fix")),
        "{}",
        quiet.out
    );
    project.write("rt.toml", b"[package]\n");
    assert_eq!(project.rt("doctor").code, 78);
}
