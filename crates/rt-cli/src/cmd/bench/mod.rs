//! `rt bench`: the benchmarks of the project, one after another, and what changes from another run (055 FR-009).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io};

use rt_json_core::{Object, Value, parse, to_string};
use rt_project::project::Project;

use crate::args::Invocation;
use crate::cmd::check::without_project;
use crate::cmd::project;
use crate::cmd::test::program::{Kind, Program, program};
use crate::cmd::test::records::{Problem, Record, of_line};
use crate::cmd::test::results::End;
use crate::cmd::test::runs::{self, Reader};
use crate::commands::{Output, exit};

pub mod stats;

use stats::{Stats, change};

/// The folder of the runs, in that of the project.
const FOLDER: &str = ".rt/bench";
/// The run that the next one is compared with when none is named.
const LAST: &str = "last";
/// How long a benchmark may take: it chooses its own time, and this only ends one that hangs.
const PATIENCE: Duration = Duration::from_secs(600);

/// The nanoseconds of one call in each sample, by the file and the name of each benchmark.
type Run = BTreeMap<String, Vec<f64>>;

/// Keeps what the benchmarks of a file measure.
struct Measures<'a> {
    path: &'a str,
    run: Run,
    problems: Vec<(String, Problem)>,
    /// What the program wrote since the last record, which says why it ends before its time.
    output: String,
    is_done: bool,
    /// How many records there are: the time of each one is its own.
    count: u32,
}

impl Reader for Measures<'_> {
    fn line(&mut self, line: &str) {
        let Some(record) = of_line(line) else {
            self.output.push_str(line);
            self.output.push('\n');
            return;
        };
        self.output.clear();
        self.count = self.count.wrapping_add(1);
        match record {
            Record::Bench { name, batch, nanos, problems } => {
                self.problems.extend(problems.into_iter().map(|problem| (format!("{} > {name}", self.path), problem)));
                if !nanos.is_empty() {
                    let name = self.free(&name);
                    self.run.insert(name, nanos.into_iter().map(|nanos| nanos / batch).collect());
                }
            }
            Record::Done { .. } => self.is_done = true,
            _ => {}
        }
    }

    fn patience(&self) -> Duration {
        PATIENCE + Duration::from_nanos(self.count.into())
    }
}

impl Measures<'_> {
    /// The name of a measure, with its number behind when the benchmark has several.
    fn free(&self, name: &str) -> String {
        let first = format!("{} > {name}", self.path);
        let others = (2..).map(|number| format!("{first} ({number})"));
        std::iter::once(first.clone()).chain(others).find(|name| !self.run.contains_key(name)).unwrap_or(first)
    }
}

/// Runs the benchmarks.
pub fn run(invocation: &Invocation) -> Output {
    for option in ["--save", "--compare"] {
        if let Some(name) = invocation.value(option).filter(|name| !is_name(name)) {
            let message = format!("`{option}` takes a name of letters, digits, `-` and `_`, not `{name}`");
            return Output::error(&message, exit::USAGE);
        }
    }
    let project = match project(invocation) {
        Ok(project) => project,
        Err(error) => return without_project(invocation, error),
    };
    let before = match before(&project, invocation.value("--compare")) {
        Ok(before) => before,
        Err(message) => return Output::error(&message, exit::FAILURE),
    };
    let (program, said) = match program(invocation, &project, Kind::Benches) {
        Ok(made) => made,
        Err(output) => return output,
    };
    let filter = invocation.value("--filter").unwrap_or_default();
    let (now, problems) = measured(&project, &program, filter);
    let mut output = Output::text(if invocation.has("--json") { json(&before, &now) } else { text(&before, &now) });
    output.err = said.err;
    for (name, problem) in &problems {
        // Writing to a string cannot fail.
        let _ = writeln!(output.err, "error: {name}: {}", problem.text);
        problem.stack.lines().for_each(|line| {
            let _ = writeln!(output.err, "    {line}");
        });
    }
    if now.is_empty() && problems.is_empty() {
        output.err.push_str("error: no benchmark has run\n");
    }
    output.code = if now.is_empty() || !problems.is_empty() { exit::FAILURE } else { exit::SUCCESS };
    let names = std::iter::once(LAST).chain(invocation.value("--save"));
    for name in names.filter(|_| !now.is_empty()) {
        // Only some benchmarks ran: the others keep what they had.
        let kept = read(&path_of(&project, name)).ok().flatten().unwrap_or_default();
        let next: Run = kept.into_iter().chain(now.clone()).collect();
        if let Err(error) = write(&path_of(&project, name), &next) {
            let _ = writeln!(output.err, "warning: cannot keep the run `{name}`: {error}");
        }
    }
    output
}

fn is_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The run to compare with: the one that is named, or the last one if there is one.
fn before(project: &Project, name: Option<&str>) -> Result<Run, String> {
    let path = path_of(project, name.unwrap_or(LAST));
    match (read(&path)?, name) {
        (Some(run), _) => Ok(run),
        (None, None) => Ok(Run::new()),
        (None, Some(name)) => Err(format!("there is no run `{name}`: `rt bench --save {name}` keeps one")),
    }
}

/// Runs the files one after another: two at once would slow each other down.
fn measured(project: &Project, program: &Program, filter: &str) -> (Run, Vec<(String, Problem)>) {
    let (mut run, mut problems) = (Run::new(), Vec::new());
    for path in &program.files {
        let mut measures =
            Measures { path, run: Run::new(), problems: Vec::new(), output: String::new(), is_done: false, count: 0 };
        let command = runs::command(&program.executable, &project.folder, &[path, "0", filter]);
        let ended = runs::run(command, &mut measures);
        let problem = match ended {
            Ok(_) if measures.is_done => None,
            Ok(End::Silent) => Some("a benchmark does not end".to_owned()),
            Ok(end) => Some(end.to_string()),
            Err(error) => Some(format!("cannot run it: {error}")),
        };
        let problem = problem.map(|text| Problem { text, stack: measures.output.trim_end().to_owned() });
        problems.append(&mut measures.problems);
        problems.extend(problem.map(|problem| (path.clone(), problem)));
        run.append(&mut measures.run);
    }
    (run, problems)
}

/// A line for each benchmark.
fn text(before: &Run, now: &Run) -> String {
    let width = now.keys().map(|name| name.chars().count()).max().unwrap_or_default();
    let mut out = String::new();
    if !now.is_empty() {
        let _ = writeln!(out, "{:width$}  {:>10}  {:>10}  {:>10}  {:>10}  outliers", "", "mean", "median", "p99", "±");
    }
    for (name, samples) in now {
        let stats = Stats::of(samples);
        let [mean, median, p99, deviation] = [stats.mean, stats.median, stats.p99, stats.deviation].map(time);
        let _ =
            write!(out, "{name:width$}  {mean:>10}  {median:>10}  {p99:>10}  {deviation:>10}  {:>8}", stats.outliers);
        if let Some(old) = before.get(name) {
            let told = match change(old, samples) {
                Some(change) if change > 0.0 => format!("{:.1} % slower", change * 100.0),
                Some(change) => format!("{:.1} % faster", -change * 100.0),
                None => "no change".to_owned(),
            };
            let _ = write!(out, "  {told}");
        }
        out.push('\n');
    }
    out
}

/// A time for a person.
fn time(nanos: f64) -> String {
    let units = [(1e9, "s"), (1e6, "ms"), (1e3, "µs")];
    let (size, unit) = units.into_iter().find(|(size, _)| nanos >= *size).unwrap_or((1.0, "ns"));
    format!("{:.2} {unit}", nanos / size)
}

/// The report for a program: one JSON value. The change is a part of the time before, or `null`.
fn json(before: &Run, now: &Run) -> String {
    let all = now.iter().map(|(name, samples)| {
        let stats = Stats::of(samples);
        let mut one = Object::new();
        one.insert("name", name.as_str());
        for (field, value) in
            [("mean", stats.mean), ("median", stats.median), ("p99", stats.p99), ("deviation", stats.deviation)]
        {
            one.insert(field, value);
        }
        one.insert("outliers", u32::try_from(stats.outliers).unwrap_or(u32::MAX));
        let change = before.get(name).and_then(|old| change(old, samples));
        one.insert("change", change.map_or(Value::Null, Value::from));
        Value::Object(one)
    });
    to_string(&Value::Array(all.collect())).unwrap_or_default() + "\n"
}

fn path_of(project: &Project, name: &str) -> PathBuf {
    project.folder.join(FOLDER).join(format!("{name}.json"))
}

/// Reads a run; none when there is no file.
fn read(path: &Path) -> Result<Option<Run>, String> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("cannot read `{}`: {error}", path.display())),
    };
    let run = parse(&bytes).ok().and_then(|value| run_of(&value));
    run.map(Some).ok_or_else(|| format!("`{}` is no run that `rt bench` kept", path.display()))
}

/// The run in a JSON array of the name and the samples of each benchmark.
fn run_of(value: &Value) -> Option<Run> {
    let one = |one: &Value| {
        let samples = one.get("samples")?.as_array()?.iter().map(Value::as_f64).collect::<Option<Vec<f64>>>()?;
        Some((one.get("name")?.as_str()?.to_owned(), samples))
    };
    value.as_array()?.iter().map(one).collect()
}

fn write(path: &Path, run: &Run) -> io::Result<()> {
    let all = run.iter().map(|(name, samples)| {
        let mut one = Object::new();
        one.insert("name", name.as_str());
        one.insert("samples", Value::Array(samples.iter().copied().map(Value::from).collect()));
        Value::Object(one)
    });
    path.parent().map_or(Ok(()), fs::create_dir_all)?;
    fs::write(path, to_string(&Value::Array(all.collect())).map_err(io::Error::other)?)
}

#[cfg(test)]
mod tests {
    use super::{Measures, Run, is_name, run_of, text, time};
    use crate::cmd::test::runs::Reader as _;

    fn run(all: &[(&str, &[f64])]) -> Run {
        all.iter().map(|(name, samples)| ((*name).to_owned(), samples.to_vec())).collect()
    }

    #[test]
    fn a_slower_run_is_told() {
        let before = run(&[("a", &[10.0, 10.2, 9.8, 10.0]), ("b", &[10.0, 10.2, 9.8, 10.0])]);
        let now = run(&[("a", &[20.0, 20.4, 19.6, 20.0]), ("b", &[10.0, 9.8, 10.2, 10.0]), ("c", &[1.0, 1.0])]);
        let shown = text(&before, &now);
        let lines: Vec<&str> = shown.lines().collect();
        assert!(lines[1].starts_with("a ") && lines[1].ends_with("100.0 % slower"), "{shown}");
        assert!(lines[2].ends_with("no change") && lines[3].ends_with('0'), "{shown}");
        assert!(text(&now, &before).contains("50.0 % faster"));
    }

    #[test]
    fn each_measure_of_a_benchmark_has_its_name() {
        let mut measures = Measures {
            path: "a.bench.ts",
            run: Run::new(),
            problems: Vec::new(),
            output: String::new(),
            is_done: false,
            count: 0,
        };
        let line = "\u{1e}rt-test {\"kind\":\"bench\",\"name\":\"x\",\"batch\":2,\"nanos\":[4,6]}";
        measures.line(line);
        measures.line("a line of the program");
        assert_eq!(measures.output, "a line of the program\n");
        measures.line(line);
        assert_eq!(measures.output, "");
        assert_eq!(measures.run, run(&[("a.bench.ts > x", &[2.0, 3.0]), ("a.bench.ts > x (2)", &[2.0, 3.0])]));
    }

    #[test]
    fn the_times_and_the_names_are_for_a_person() {
        assert_eq!([time(1.5), time(2500.0), time(3e6), time(4e9)], ["1.50 ns", "2.50 µs", "3.00 ms", "4.00 s"]);
        assert!(is_name("before_2-x") && !is_name("../x") && !is_name(""));
    }

    #[test]
    fn another_json_is_no_run() {
        let read = |text: &str| run_of(&rt_json_core::parse(text.as_bytes()).expect("JSON"));
        assert_eq!(read(r#"[{"name":"a","samples":[1,2]}]"#), Some(run(&[("a", &[1.0, 2.0])])));
        assert_eq!(read(r#"[{"name":"a","samples":["x"]}]"#), None);
    }
}
