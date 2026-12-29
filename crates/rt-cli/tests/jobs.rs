//! `rt jobs history` (044 FR-022): the runs that a program recorded.

mod support;

use support::{MANIFEST, Project, Ran};

const RUNS: &str = r#"{"scheduledAt":"2026-12-21T03:00:00Z","startedAt":"2026-12-21T03:00:00.002Z","endedAt":"2026-12-21T03:00:01.502Z","milliseconds":1500,"attempt":1,"result":"failed","core":0,"error":"TypeError: no\nmore"}
{"scheduledAt":"2026-12-21T03:00:00Z","startedAt":"2026-12-21T03:00:02.502Z","endedAt":"2026-12-21T03:00:02.514Z","milliseconds":12,"attempt":2,"result":"done","core":0}
{"scheduledAt":"2026-12-22T03:00:00Z","startedAt":"2026-12-22T03:0"#;

const SHOWN: &str = "\
SCHEDULED             RESULT   ATTEMPT        TIME
2026-12-21T03:00:00Z  done           2       12 ms
2026-12-21T03:00:00Z  failed         1     1500 ms  TypeError: no
";

#[test]
fn the_history_has_the_newest_run_first() {
    let project = Project::app(&[(".rt/jobs/clean.jsonl", RUNS)]);
    assert_eq!(project.rt("jobs history clean"), Ran::new(0, SHOWN, ""));
    let json = project.rt("jobs history clean --json");
    let runs = rt_json_core::parse(json.out.as_bytes()).expect("JSON");
    let attempts: Vec<Option<i64>> =
        runs.as_array().expect("a list").iter().map(|run| run.get("attempt")?.as_i64()).collect();
    assert_eq!(attempts, [Some(2), Some(1)]);
}

#[test]
fn the_records_are_where_the_manifest_says() {
    let project = Project::app(&[("state/clean.jsonl", RUNS)]);
    project.write("rt.toml", format!("{MANIFEST}[jobs]\nstorage = \"state\"\n").as_bytes());
    assert_eq!(project.rt("jobs history clean").out, SHOWN);
}

#[test]
fn a_job_without_runs_and_a_wrong_action_say_so() {
    let project = Project::app(&[]);
    let missing = project.rt("jobs history clean");
    assert!(missing.code == 1 && missing.err.contains("the job `clean` has no runs in `"), "{missing:?}");
    for wrong in ["jobs", "jobs history", "jobs stop clean", "jobs history ../clean"] {
        assert_eq!(project.rt(wrong).code, 2, "{wrong}");
    }
}
