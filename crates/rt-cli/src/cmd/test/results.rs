//! What the tests of a file gave: the records of its process, with what the program wrote among them, and
//! how the process ended.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use super::pages::Pages;
use super::records::{Problem, Record, of_line};
use super::runs::Reader;
use super::snapshots::difference;

/// The name of what fails for the whole file.
pub const FILE: &str = "the file";
/// What a process has besides the time of the test that runs, to say that it has not ended in it.
const MARGIN: Duration = Duration::from_secs(5);
/// How long a process may load its modules or run a hook of a whole suite, which have no limit of their own.
const OUTSIDE: Duration = Duration::from_secs(120);

/// A test that ran, as its last try ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Ran {
    /// Its name, after those of its suites.
    pub name: String,
    /// How long it took, in milliseconds.
    pub millis: f64,
    /// What is wrong with it; nothing when it passed.
    pub problems: Vec<Problem>,
    /// What it wrote.
    pub output: String,
}

/// What a file gave.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Results {
    /// Its tests, in the order they ran.
    pub tests: Vec<Ran>,
    /// What is wrong with the hooks of its suites or with the file, each with the name of what failed.
    pub others: Vec<(String, Problem)>,
    /// The snapshots of the tests, by their names.
    pub snapshots: BTreeMap<String, String>,
    /// What the tests leave of their pages, by the names of the tests.
    pub pages: BTreeMap<String, Pages>,
    /// What the process says of the coverage.
    pub cover: String,
}

impl Results {
    /// Whether the file has nothing to say: it has no test that was asked for.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tests.is_empty() && self.others.is_empty()
    }

    /// Whether every test ran to its end, so that no snapshot is missing because of what failed before it.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.failures() == 0
    }

    /// How many tests failed, with what failed besides them.
    #[must_use]
    pub fn failures(&self) -> usize {
        self.tests.iter().filter(|test| !test.problems.is_empty()).count() + self.others.len()
    }
}

/// How a process ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// By itself, with a code.
    Code(i32),
    /// By a signal.
    Signal(i32),
    /// `rt test` ended it, because it said nothing for longer than its test may take.
    Silent,
}

impl fmt::Display for End {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Code(code) => write!(f, "the process ended with the code {code}"),
            Self::Signal(signal) => write!(f, "the process ended by the signal {signal}"),
            Self::Silent => f.write_str("the test did not end nor let the others of its file run"),
        }
    }
}

/// Follows the lines of a process.
#[derive(Debug, Default)]
pub struct Follower {
    results: Results,
    /// The test that runs, and how long it may take.
    current: Option<(String, Duration)>,
    /// How many records there are, which make the time of the next one its own.
    count: u32,
    /// The snapshots of the test that runs, which count when it ends for the last time.
    taken: BTreeMap<String, String>,
    /// Its snapshots with the name and another text than one before.
    clashes: Vec<Problem>,
    /// What it leaves of its pages, which counts then too.
    pages: Pages,
    /// What the program wrote since the last record.
    output: String,
    /// Whether everything ran.
    is_done: bool,
}

impl Reader for Follower {
    fn line(&mut self, line: &str) {
        let Some(record) = of_line(line) else {
            self.output.push_str(line);
            self.output.push('\n');
            return;
        };
        self.count = self.count.wrapping_add(1);
        // The record is on a line of its own, behind the end of the one before it.
        let written = std::mem::take(&mut self.output);
        let output = written.strip_suffix('\n').unwrap_or(&written).to_owned();
        match record {
            Record::Start { name, timeout } => {
                self.taken.clear();
                self.clashes.clear();
                self.pages = Pages::default();
                self.current = Some((name, Duration::try_from_secs_f64(timeout / 1000.0).unwrap_or(OUTSIDE)));
            }
            Record::Snapshot { key, text } => {
                self.output = output;
                self.take(key, text);
            }
            Record::Screenshot(screenshot) => {
                self.output = output;
                self.pages.screenshots.push(screenshot);
            }
            Record::Trace(trace) => {
                self.output = output;
                self.pages.traces.push(trace);
            }
            Record::End { again: true, .. } | Record::Bench { .. } => {}
            Record::End { name, millis, problems, .. } => self.end(Ran { name, millis, problems, output }),
            Record::Hook { name, mut problems } => {
                if let Some(last) = problems.last_mut() {
                    add(&mut last.stack, &output);
                }
                self.results.others.extend(problems.into_iter().map(|problem| (name.clone(), problem)));
            }
            Record::Done { cover } => {
                self.results.cover = cover;
                self.is_done = true;
            }
        }
    }

    fn patience(&self) -> Duration {
        let limit = self.current.as_ref().map_or(OUTSIDE, |(_, limit)| *limit + MARGIN);
        // Two tests with the same limit each have it whole.
        limit + Duration::from_nanos(self.count.into())
    }
}

impl Follower {
    /// Keeps a test that ended for the last time, with what it took.
    fn end(&mut self, mut ran: Ran) {
        self.current = None;
        ran.problems.append(&mut self.clashes);
        self.results.snapshots.append(&mut self.taken);
        let mut pages = std::mem::take(&mut self.pages);
        if pages != Pages::default() {
            // Another test of the file may have the same name.
            let all = self.results.pages.entry(ran.name.clone()).or_default();
            all.screenshots.append(&mut pages.screenshots);
            all.traces.append(&mut pages.traces);
        }
        self.results.tests.push(ran);
    }

    /// Keeps a snapshot. The first of a name is the one that is compared, so another one has to be equal.
    fn take(&mut self, key: String, text: String) {
        let Some(first) = self.taken.get(&key).or_else(|| self.results.snapshots.get(&key)) else {
            self.taken.insert(key, text);
            return;
        };
        if *first != text {
            let text = format!(
                "two snapshots are named {key:?} and have other texts: give a name of its own to each test and to each \
                 snapshot\n{}",
                difference(first, &text)
            );
            self.clashes.push(Problem { text, ..Problem::default() });
        }
    }

    /// What the file gave, once its process ended.
    #[must_use]
    pub fn finish(mut self, end: &End) -> Results {
        if self.is_done {
            return self.results;
        }
        let text = if self.results.tests.is_empty() && self.current.is_none() {
            end.to_string()
        } else {
            format!("{end}; the tests after it did not run")
        };
        if let Some((name, _)) = self.current.take() {
            let problems = vec![Problem { text, ..Problem::default() }];
            self.results.tests.push(Ran { name, millis: 0.0, problems, output: self.output });
        } else {
            let stack = self.output.trim_end().to_owned();
            self.results.others.push((FILE.to_owned(), Problem { text, stack }));
        }
        self.results
    }
}

/// Adds what a hook wrote under where it failed: the report of a hook has no other place for it.
fn add(stack: &mut String, output: &str) {
    if !stack.is_empty() && !output.is_empty() {
        stack.push('\n');
    }
    stack.push_str(output.trim_end());
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rt_json_core::Value;

    use super::{End, Follower, MARGIN, OUTSIDE, Problem, Results};
    use crate::cmd::test::runs::Reader as _;

    fn follow(lines: &[&str], end: &End) -> Results {
        let mut follower = Follower::default();
        for line in lines {
            follower.line(&line.replace('@', "\u{1e}rt-test "));
        }
        follower.finish(end)
    }

    #[test]
    fn what_a_test_writes_is_its_own() {
        let mut follower = Follower::default();
        let start = "\u{1e}rt-test {\"kind\":\"start\",\"name\":\"a\",\"timeout\":20}";
        assert_eq!(follower.patience(), OUTSIDE);
        follower.line("before");
        assert_eq!(follower.patience(), OUTSIDE);
        follower.line(start);
        assert_eq!(follower.patience(), Duration::from_millis(20) + MARGIN + Duration::from_nanos(1));
        let lines = [
            "",
            r#"@{"kind":"start","name":"a","timeout":1}"#,
            "one",
            "two",
            "",
            r#"@{"kind":"end","name":"a","ms":2,"problems":[]}"#,
            "",
            r#"@{"kind":"done"}"#,
        ];
        let results = follow(&lines, &End::Code(0));
        assert_eq!(results.failures(), 0);
        assert_eq!((results.tests[0].output.as_str(), results.tests[0].millis), ("one\ntwo\n", 2.0));
    }

    #[test]
    fn only_the_last_try_of_a_test_counts() {
        let start = r#"@{"kind":"start","name":"a","timeout":1}"#;
        let first = r#"@{"kind":"end","name":"a","again":true,"ms":2,"problems":[{"text":"no"}]}"#;
        let taken = |key: &str| format!(r#"@{{"kind":"snapshot","key":"{key}","text":"t"}}"#);
        let last = r#"@{"kind":"end","name":"a","again":false,"ms":3,"problems":[]}"#;
        let lines = [start, &taken("x"), first, start, &taken("y"), last, r#"@{"kind":"done"}"#];
        let results = follow(&lines, &End::Code(0));
        assert_eq!((results.tests.len(), results.failures()), (1, 0));
        assert_eq!(results.snapshots.keys().collect::<Vec<_>>(), ["y"]);
    }

    /// Two snapshots with one name would leave the first without its comparison.
    #[test]
    fn two_snapshots_of_one_name_have_the_same_text() {
        let start = |name: &str| format!(r#"@{{"kind":"start","name":"{name}","timeout":1}}"#);
        let taken = |text: &str| format!(r#"@{{"kind":"snapshot","key":"a > 1","text":"{text}"}}"#);
        let end = |name: &str| format!(r#"@{{"kind":"end","name":"{name}","ms":3,"problems":[]}}"#);
        let done = r#"@{"kind":"done"}"#;
        let (start, end) = (start("a"), end("a"));
        let same = [&start, &taken("t"), &taken("t"), &end, &start, &taken("t"), &end, done];
        assert_eq!(follow(&same, &End::Code(0)).failures(), 0);
        let in_one = follow(&[&start, &taken("t"), &taken("u"), &end, done], &End::Code(0));
        assert_eq!(in_one.failures(), 1);
        let problem = &in_one.tests[0].problems[0].text;
        assert!(problem.starts_with("two snapshots are named \"a > 1\""), "{problem}");
        let in_two = follow(&[&start, &taken("t"), &end, &start, &taken("u"), &end, done], &End::Code(0));
        assert_eq!((in_two.tests[0].problems.len(), in_two.tests[1].problems.len()), (0, 1));
    }

    #[test]
    fn two_tests_of_one_name_keep_the_pages_of_both() {
        let start = r#"@{"kind":"start","name":"a","timeout":1}"#;
        let trace = |number: u8| format!(r#"@{{"kind":"trace","trace":{number}}}"#);
        let end = r#"@{"kind":"end","name":"a","ms":3,"problems":[]}"#;
        let lines = [start, &trace(1), end, start, &trace(2), end, r#"@{"kind":"done"}"#];
        let results = follow(&lines, &End::Code(0));
        assert_eq!(results.pages["a"].traces, [Value::from(1_i64), Value::from(2_i64)]);
    }

    #[test]
    fn a_process_that_ends_in_a_test_fails_that_test() {
        let lines = [r#"@{"kind":"start","name":"a","timeout":1}"#, "last words"];
        let results = follow(&lines, &End::Signal(6));
        assert!(!results.is_whole());
        let text = "the process ended by the signal 6; the tests after it did not run".to_owned();
        assert_eq!(results.tests[0].problems, [Problem { text, ..Problem::default() }]);
        assert_eq!(results.tests[0].output, "last words\n");
        let results = follow(&lines, &End::Silent);
        assert!(results.tests[0].problems[0].text.starts_with("the test did not end"));
    }

    #[test]
    fn a_file_that_does_not_start_and_a_hook_that_fails_are_told() {
        let results = follow(&["ERR"], &End::Code(70));
        let stack = "ERR".to_owned();
        assert_eq!(results.others[0].1, Problem { text: "the process ended with the code 70".to_owned(), stack });
        let hook = r#"@{"kind":"hook","name":"s > afterAll","problems":[{"text":"no"}]}"#;
        let results = follow(&["why", "", hook, r#"@{"kind":"done"}"#], &End::Code(1));
        assert_eq!((results.failures(), results.others[0].0.as_str()), (1, "s > afterAll"));
        assert_eq!(results.others[0].1.stack, "why");
    }
}
