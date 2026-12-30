//! `cargo xtask advisory` with a `gh` that writes down what it is told (056 T009).

use std::fs;

use xtask::advisory::{Advisory, publish};
use xtask::release::Publisher;
use xtask::temp::TempDir;

const TEST: &str = r#"{
  "summary": "A long header stops the process",
  "description": "A request with a header of 64 KiB stops the process. Put a proxy in front.",
  "affected": ">=0.1.0 <0.1.3",
  "fixed": "0.1.3",
  "severity": "high"
}"#;

/// Publishes the test advisory with an answer and a `gh` with this text; gives the result, the question and what `gh` got.
fn published(answer: &str, text: &str) -> (Result<String, String>, String, String) {
    let folder = TempDir::new("advisory").expect("a folder");
    let (told, program) = (folder.join("told"), folder.join("gh"));
    let script = format!("#!/bin/sh\necho \"$*\" >> '{0}'\ncat >> '{0}'\n{text}\n", told.display());
    fs::write(&program, script).expect("a program");
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(&program, mode).expect("a program that runs");
    let mut question = String::new();
    let mut ask = |asked: &str| {
        asked.clone_into(&mut question);
        Ok(answer.to_owned())
    };
    let advisory = Advisory::read(TEST).expect("an advisory");
    let program = program.display().to_string();
    let done = publish(&advisory, &mut Publisher { program, ask: &mut ask });
    (done, question, fs::read_to_string(told).unwrap_or_default())
}

const ANSWERS: &str = "case $3 in POST) echo GHSA-1;; PATCH) echo https://github.example/GHSA-1;; esac";

#[test]
fn nothing_is_published_without_the_word() {
    for answer in ["", "yes\n", "high\n"] {
        let (done, question, told) = published(answer, ANSWERS);
        assert_eq!((done, told.as_str()), (Err("nothing was published".to_owned()), ""));
        assert!(question.contains("A long header") && question.contains(">=0.1.0 <0.1.3, corrected in 0.1.3"));
    }
}

#[test]
fn an_advisory_is_a_draft_and_then_everybody_sees_it() {
    let (done, _, told) = published("publish\n", ANSWERS);
    let lines: Vec<&str> = told.lines().collect();
    let all = "repos/yadisnel/runtime-typescript/security-advisories";
    assert_eq!(lines[0], format!("api --method POST {all} --input - --jq .ghsa_id"));
    let body = "{\"package\":{\"ecosystem\":\"other\",\"name\":\"rt\"},\"vulnerable_version_range\":\">=0.1.0 <0.1.3\",\
                \"patched_versions\":\"0.1.3\"";
    assert!(lines[1].contains(body) && lines[1].contains("\"severity\":\"high\""), "{told}");
    assert!(told.ends_with(&format!("api --method PATCH {all}/GHSA-1 -f state=published --jq .html_url\n")), "{told}");
    let form = "https://github.example/GHSA-1\nWrite it in https://registry.rt.invalid/advisories/new for `rt audit`:\n  \
                package: rt\n  affected: >=0.1.0 <0.1.3\n  fixed: 0.1.3\n  severity: high\n  \
                description: A long header stops the process https://github.example/GHSA-1\n";
    assert_eq!(done.as_deref(), Ok(form));
}

#[test]
fn what_gh_refuses_is_said() {
    let (done, _, _) = published("publish", "exit 1");
    assert!(done.is_err_and(|why| why.starts_with("there is no draft: ")));
    let (done, _, _) = published("publish", "[ $3 = POST ] && echo GHSA-1");
    assert!(done.is_err_and(|why| why.starts_with("GHSA-1 is still a draft: ")));
}

#[test]
fn a_file_with_a_wrong_field_is_no_advisory() {
    let without = |field: &str, other: &str| Advisory::read(&TEST.replace(field, other)).expect_err(field);
    assert_eq!(without("\"summary\"", "\"title\""), "it has no `summary`");
    assert_eq!(
        without("A long header stops the process\"", "One\\ntwo\""),
        "`summary` is one line of at most 1024 characters"
    );
    assert_eq!(without(">=0.1.0 <0.1.3", "some"), "`affected` is not a requirement: `some`");
    assert_eq!(without("\"0.1.3\"", "\"0.1\""), "`fixed` is not a version: `0.1`");
    assert_eq!(without("\"high\"", "\"bad\""), "`bad` is not a severity");
    assert!(without("{", "").starts_with("it is no JSON: "));
    let open = Advisory::read(&TEST.replace("  \"fixed\": \"0.1.3\",\n", "")).expect("an advisory");
    assert_eq!(open.fixed, None);
}
