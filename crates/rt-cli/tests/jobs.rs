//! `rt jobs`: the runs that a program recorded, and what the process that runs answers.

mod support;

use std::io::{BufRead as _, BufReader, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::thread;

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
    for wrong in
        ["jobs", "jobs history", "jobs stop clean", "jobs history ../clean", "jobs run", "jobs run .a", "jobs list a"]
    {
        assert_eq!(project.rt(wrong).code, 2, "{wrong}");
    }
}

/// A process of `project` that gives `answer` to whoever asks `question`.
fn process(project: &Project, question: &'static str, answer: &'static str) -> thread::JoinHandle<()> {
    project.write(".rt/jobs/run/.keep", b"");
    // One that ended left this one.
    let ended = project.0.join(".rt/jobs/run/a.sock");
    drop(UnixListener::bind(&ended).expect("a socket"));
    // A program that another test is starting has a copy of the socket until it runs, and takes connections meanwhile.
    while UnixStream::connect(&ended).is_ok() {
        thread::yield_now();
    }
    let listener = UnixListener::bind(project.0.join(".rt/jobs/run/b.sock")).expect("a socket");
    thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a question");
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).expect("a line");
        assert_eq!(line, format!("{question}\n"));
        (&stream).write_all(answer.as_bytes()).expect("an answer");
    })
}

const JOBS: &str = r#"[{"name":"clean","cron":"0 3 * * *","timezone":"UTC","next":"2026-12-23T03:00:00Z","running":0,"last":{"result":"done"}},{"name":"a","cron":"@daily","timezone":"Europe/Madrid","next":null,"running":0,"last":null}]
"#;

#[test]
fn the_list_is_that_of_the_process_that_runs() {
    let project = Project::app(&[]);
    let nobody = project.rt("jobs list");
    assert!(nobody.code == 1 && nobody.err.contains("no process with jobs runs in `"), "{nobody:?}");
    let answers = process(&project, "list", JOBS);
    let shown = "\
NAME   NEXT                  LAST     SCHEDULE
clean  2026-12-23T03:00:00Z  done     0 3 * * * UTC
a      -                     -        @daily Europe/Madrid
";
    assert_eq!(project.rt("jobs list"), Ran::new(0, shown, ""));
    answers.join().expect("the question");
}

#[test]
fn a_run_that_fails_is_a_failure_of_the_command() {
    let run = RUNS.lines().next().expect("a run");
    let project = Project::app(&[]);
    let answers = process(&project, "run clean", run);
    let ran = project.rt("jobs run clean");
    assert_eq!((ran.code, ran.out.lines().last()), (1, SHOWN.lines().last()), "{ran:?}");
    answers.join().expect("the question");
}

#[test]
fn an_unknown_job_is_an_error_of_the_process() {
    let project = Project::app(&[]);
    let answers = process(&project, "run other", r#"{"error":"There is no job"}"#);
    let ran = project.rt("jobs run other");
    assert!(ran.code == 1 && ran.err.contains("There is no job"), "{ran:?}");
    answers.join().expect("the question");
}

#[test]
fn the_history_of_the_jobs_that_replicas_share_is_that_of_the_process() {
    let project = Project::app(&[(".rt/jobs/clean.jsonl", RUNS)]);
    project.write("rt.toml", format!("{MANIFEST}[jobs]\nleader = \"redis\"\n").as_bytes());
    let answers = process(&project, "history clean", "[]");
    assert_eq!(project.rt("jobs history clean").out, format!("{}\n", SHOWN.lines().next().expect("the titles")));
    answers.join().expect("the question");
}
