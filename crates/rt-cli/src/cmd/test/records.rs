//! What a process that runs tests or benchmarks says (055): the lines that `std/test/report.ts` writes among those of the
//! program.

use rt_json_core::{Value, parse};

use super::pages::Screenshot;

/// What starts a line of the report.
pub(super) const MARK: &str = "\u{1e}rt-test ";

/// What is wrong with a test, and the calls that led to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Problem {
    /// What is wrong.
    pub text: String,
    /// The calls, one in each line.
    pub stack: String,
}

/// Something that happened in the process.
#[derive(Clone, Debug, PartialEq)]
pub enum Record {
    /// A test begins. It has to end in `timeout` milliseconds, with its hooks.
    Start {
        /// Its name, after those of its suites.
        name: String,
        /// How long the process may be silent.
        timeout: f64,
    },
    /// A test ended.
    End {
        /// Its name.
        name: String,
        /// Whether it failed and runs again now.
        again: bool,
        /// How long it took, in milliseconds.
        millis: f64,
        /// What is wrong with it.
        problems: Vec<Problem>,
    },
    /// A test took a snapshot.
    Snapshot {
        /// Its name, which no other of the file has.
        key: String,
        /// What it is now.
        text: String,
    },
    /// A test expects a screenshot.
    Screenshot(Screenshot),
    /// What happened in a page of a test that failed.
    Trace(Value),
    /// A hook of a whole suite failed.
    Hook {
        /// The suite and the hook.
        name: String,
        /// What is wrong with it.
        problems: Vec<Problem>,
    },
    /// A benchmark was measured, or failed.
    Bench {
        /// Its name.
        name: String,
        /// How many calls each time is of.
        batch: f64,
        /// The nanoseconds of each batch.
        nanos: Vec<f64>,
        /// What is wrong with it.
        problems: Vec<Problem>,
    },
    /// Everything ran.
    Done {
        /// How many times the process went through each place, as [`super::coverage::add`] reads it.
        cover: String,
    },
}

/// The record in a line; none in a line of the program.
#[must_use]
pub fn of_line(line: &str) -> Option<Record> {
    let value = parse(line.strip_prefix(MARK)?.as_bytes()).ok()?;
    let text = |field: &str| value.get(field).and_then(Value::as_str).map(str::to_owned);
    let number = |field: &str| value.get(field).and_then(Value::as_f64);
    let problems = || value.get("problems").and_then(Value::as_array).unwrap_or_default().iter().map(problem).collect();
    Some(match value.get("kind")?.as_str()? {
        "start" => Record::Start { name: text("name")?, timeout: number("timeout")? },
        "end" => Record::End {
            name: text("name")?,
            again: value.get("again").and_then(Value::as_bool).unwrap_or(false),
            millis: number("ms")?,
            problems: problems(),
        },
        "snapshot" => Record::Snapshot { key: text("key")?, text: text("text")? },
        "screenshot" => Record::Screenshot(Screenshot {
            name: text("name")?,
            engine: text("engine")?,
            ratio: number("ratio")?,
            image: text("image")?,
        }),
        "trace" => Record::Trace(value.get("trace")?.clone()),
        "hook" => Record::Hook { name: text("name")?, problems: problems() },
        "bench" => Record::Bench {
            name: text("name")?,
            batch: number("batch").unwrap_or(1.0),
            nanos: value
                .get("nanos")
                .and_then(Value::as_array)
                .unwrap_or_default()
                .iter()
                .filter_map(Value::as_f64)
                .collect(),
            problems: problems(),
        },
        "done" => Record::Done { cover: text("cover").unwrap_or_default() },
        _ => return None,
    })
}

fn problem(value: &Value) -> Problem {
    let text = |field: &str| value.get(field).and_then(Value::as_str).unwrap_or_default().to_owned();
    Problem { text: text("text"), stack: text("stack") }
}

#[cfg(test)]
mod tests {
    use rt_json_core::Value;

    use super::{Problem, Record, Screenshot, of_line};

    #[test]
    fn a_line_of_the_program_is_no_record() {
        assert_eq!(of_line("hello"), None);
        assert_eq!(of_line("rt-test {\"kind\":\"done\"}"), None);
        assert_eq!(of_line("\u{1e}rt-test {\"kind\":\"other\"}"), None);
        assert_eq!(of_line("\u{1e}rt-test {"), None);
    }

    #[test]
    fn each_kind_of_record_has_its_fields() {
        let read = |json: &str| of_line(&format!("\u{1e}rt-test {json}"));
        let start = Record::Start { name: "a > b".to_owned(), timeout: 5000.0 };
        assert_eq!(read(r#"{"kind":"start","name":"a > b","timeout":5000}"#), Some(start));
        let problems = vec![Problem { text: "wrong".to_owned(), stack: "at a.ts:1:2".to_owned() }];
        let end = Record::End { name: "a".to_owned(), again: true, millis: 1.5, problems: problems.clone() };
        let json = r#""problems":[{"text":"wrong","stack":"at a.ts:1:2"}]"#;
        assert_eq!(read(&format!(r#"{{"kind":"end","name":"a","again":true,"ms":1.5,{json}}}"#)), Some(end));
        let hook = Record::Hook { name: "afterAll".to_owned(), problems: problems.clone() };
        assert_eq!(read(&format!(r#"{{"kind":"hook","name":"afterAll",{json}}}"#)), Some(hook));
        let snapshot = Record::Snapshot { key: "a > 1".to_owned(), text: "x\ny".to_owned() };
        assert_eq!(read(r#"{"kind":"snapshot","key":"a > 1","text":"x\ny"}"#), Some(snapshot));
        let (name, engine, image) = ("home".to_owned(), "firefox".to_owned(), "QUJD".to_owned());
        let screenshot = Record::Screenshot(Screenshot { name, engine, ratio: 0.5, image });
        let json = r#"{"kind":"screenshot","name":"home","engine":"firefox","ratio":0.5,"image":"QUJD"}"#;
        assert_eq!(read(json), Some(screenshot));
        assert_eq!(read(r#"{"kind":"trace","trace":7}"#), Some(Record::Trace(Value::from(7_i64))));
        let bench = Record::Bench { name: "b".to_owned(), batch: 10.0, nanos: vec![1.0, 2.5], problems: Vec::new() };
        assert_eq!(read(r#"{"kind":"bench","name":"b","batch":10,"nanos":[1,2.5]}"#), Some(bench));
        assert_eq!(read(r#"{"kind":"done"}"#), Some(Record::Done { cover: String::new() }));
    }
}
