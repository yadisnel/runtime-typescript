//! The coverage of the modules of `std/`: what the programs of the tests of the compiler go through of each one. Those
//! tests write it in the folder that `RT_STD_COVERAGE` names, in the form that
//! `rtc-codegen-cranelift/tests/insts/covered_library.rs` says.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::process::Command;

use crate::coverage::{Measured, Metric, Summary, failed_tests, unit_of};
use crate::coverage_gaps::{FileGaps, Gaps};
use crate::ctx;

/// What the name of a module of the library starts with.
const LIBRARY: &str = "rt:";
/// The variable that names the folder.
const FOLDER: &str = "RT_STD_COVERAGE";

/// The places of a file, by their numbers.
#[derive(Debug, Default)]
struct Places {
    /// The number and the byte of each statement.
    statements: Vec<(u32, usize)>,
    /// The number, the byte and the name of each function.
    functions: Vec<(u32, usize, String)>,
    /// The byte of each branch and the numbers of its ways.
    branches: Vec<(usize, Vec<u32>)>,
}

/// The places that ran of each module.
type Ran = HashMap<String, HashSet<u32>>;

fn number<T: std::str::FromStr>(word: Option<&str>) -> Option<T> {
    word?.parse().ok()
}

/// The name of a module and its places, from the text of its file.
fn places(text: &str) -> Option<(String, Places)> {
    let mut lines = text.lines();
    let name = lines.next()?.to_owned();
    let mut out = Places::default();
    for line in lines {
        let mut words = line.splitn(4, ' ');
        match words.next()? {
            "s" => out.statements.push((number(words.next())?, number(words.next())?)),
            "f" => out.functions.push((
                number(words.next())?,
                number(words.next())?,
                words.next().unwrap_or_default().to_owned(),
            )),
            "b" => {
                let mut numbers = line.split(' ').skip(1);
                let at = number(numbers.next())?;
                out.branches.push((at, numbers.map(|way| way.parse().ok()).collect::<Option<_>>()?));
            }
            _ => return None,
        }
    }
    Some((name, out))
}

/// Adds what a program went through, from the text of its file.
fn add(ran: &mut Ran, text: &str) {
    for line in text.lines() {
        let mut words = line.split(' ');
        let Some(module) = words.next() else { continue };
        ran.entry(module.to_owned()).or_default().extend(words.filter_map(|word| word.parse::<u32>().ok()));
    }
}

fn metric(ran: impl Iterator<Item = bool>) -> Metric {
    ran.fold(Metric::default(), |all, ran| Metric {
        covered: all.covered + f64::from(u8::from(ran)),
        count: all.count + 1.0,
    })
}

/// The number of the line of a byte, from 1.
fn line_of(text: &str, at: usize) -> u64 {
    let before = text.as_bytes().get(..at).unwrap_or(text.as_bytes());
    1 + before.iter().map(|byte| u64::from(*byte == b'\n')).sum::<u64>()
}

/// What ran of a file with the text `text`, and what did not. A line runs when one of the statements that start in it
/// does.
fn measured(places: &Places, text: &str, ran: &HashSet<u32>) -> (Summary, Gaps) {
    let line = |at: usize| line_of(text, at);
    let mut lines: BTreeMap<u64, bool> = BTreeMap::new();
    for (number, at) in &places.statements {
        *lines.entry(line(*at)).or_insert(false) |= ran.contains(number);
    }
    let ways = || places.branches.iter().flat_map(|(at, ways)| ways.iter().enumerate().map(move |way| (*at, way)));
    let summary = Summary {
        lines: metric(lines.values().copied()),
        functions: metric(places.functions.iter().map(|(number, ..)| ran.contains(number))),
        branches: metric(ways().map(|(_, (_, number))| ran.contains(number))),
    };
    let functions = places.functions.iter().filter(|(number, ..)| !ran.contains(number));
    let branches = ways().filter(|(_, (_, number))| !ran.contains(number));
    let gaps = Gaps {
        is_unloaded: false,
        lines: lines.iter().filter(|(_, ran)| !**ran).map(|(line, _)| *line).collect(),
        functions: functions.map(|(_, at, name)| format!("{} {name}", line(*at))).collect(),
        branches: branches.map(|(at, (way, _))| format!("{} way {}", line(at), way + 1)).collect(),
    };
    (summary, gaps)
}

/// Each file of `folder`, with its text.
fn texts(folder: &Path) -> Result<Vec<String>, String> {
    let entries = ctx(std::fs::read_dir(folder), format!("coverage: {}", folder.display()))?;
    entries.map(|entry| ctx(entry.and_then(|entry| std::fs::read_to_string(entry.path())), "coverage")).collect()
}

/// The modules of `std/` of the repository at `root` and their gaps, from what the tests wrote in `folder`.
///
/// # Errors
///
/// A file that cannot be read or that does not have the form.
pub fn read(root: &Path, folder: &Path) -> Result<(BTreeMap<String, Summary>, FileGaps), String> {
    let mut ran = Ran::new();
    texts(&folder.join("ran"))?.iter().for_each(|text| add(&mut ran, text));
    let (mut summaries, mut gaps) = (BTreeMap::<String, Summary>::new(), FileGaps::new());
    for text in texts(&folder.join("places"))? {
        let (name, places) = places(&text).ok_or("coverage: the places of a module do not have their form")?;
        let Some(path) = name.strip_prefix(LIBRARY).map(|name| format!("std/{name}")) else { continue };
        // The build makes some modules of its own.
        let Ok(source) = std::fs::read_to_string(root.join(&path)) else { continue };
        let Some(unit) = unit_of(&path) else { continue };
        let none = HashSet::new();
        let (summary, missed) = measured(&places, &source, ran.get(&name).unwrap_or(&none));
        let missed = Gaps { is_unloaded: !ran.contains_key(&name), ..missed };
        summaries.entry(unit).or_default().add(&summary);
        if !missed.is_empty() {
            gaps.insert(path, missed);
        }
    }
    Ok((summaries, gaps))
}

/// Runs the programs of the tests and gives what they go through of `std/`, with the error of the tests when one fails.
///
/// # Errors
///
/// Tests that do not build or that leave nothing.
pub(crate) fn run(root: &Path, dir: &Path) -> Result<Measured, String> {
    let folder = dir.join("std");
    let _ = std::fs::remove_dir_all(&folder);
    let mut command = Command::new("cargo");
    command.args(["test", "--package", "rtc-codegen-cranelift", "--test", "insts"]).current_dir(root);
    let output = ctx(command.env(FOLDER, &folder).output(), "coverage: cannot run cargo")?;
    let failed = (!output.status.success()).then(|| failed_tests(&output, "the programs of `std/`"));
    let read = read(root, &folder);
    let (summaries, gaps) = read.map_err(|error| failed.clone().unwrap_or(error))?;
    Ok(Measured { summaries, gaps, red: failed.into_iter().collect() })
}

#[cfg(test)]
mod tests {
    use super::read;
    use crate::coverage::Metric;
    use crate::coverage_gaps::text;
    use crate::temp::TempDir;
    use std::fs;

    /// `f` has a branch, `g` is in one line with a statement of `f`, and nothing loads `client/dom.ts`.
    const CODE: &str = "function f(a) {\n  if (a) {\n    return 1;\n  }\n  return 2;\n}\nfunction g() {}\n";

    #[test]
    fn a_module_has_what_its_programs_run_together() {
        let root = TempDir::new("coverage-std").expect("a folder");
        let folder = root.join("measured");
        for (path, text) in [
            ("std/a/mod.ts", CODE),
            ("std/a/client/dom.ts", "g();\n"),
            ("measured/places/a.txt", "rt:a/mod.ts\ns 1 18\ns 2 31\ns 4 47\nf 0 0 f\nf 5 59 g\nb 18 2 3\n"),
            ("measured/places/dom.txt", "rt:a/client/dom.ts\ns 0 0\n"),
            ("measured/places/made.txt", "rt:application.ts\ns 0 0\n"),
            ("measured/ran/1", "rt:a/mod.ts 0 1 2\n"),
            ("measured/ran/2", "rt:a/mod.ts 0 1 2\nrt:application.ts 0\n"),
        ] {
            let path = root.join(path);
            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, text).expect("a file");
        }
        let (summaries, gaps) = read(&root, &folder).expect("what ran");
        let summary = summaries["std/a"];
        assert_eq!(summaries.len(), 1);
        assert_eq!(summary.lines, Metric { covered: 2.0, count: 4.0 });
        assert_eq!(summary.functions, Metric { covered: 1.0, count: 2.0 });
        assert_eq!(summary.branches, Metric { covered: 1.0, count: 2.0 });
        assert_eq!(
            text(&gaps, |unit| unit == "std/a"),
            "gaps std/a/client/dom.ts\n  no program loads it\ngaps std/a/mod.ts\n  lines: 5\n  functions: 7 g\n  branches: 2 way 2\n"
        );
        fs::write(folder.join("places/a.txt"), "rt:a/mod.ts\nx 1\n").expect("a file");
        assert!(read(&root, &folder).is_err());
    }
}
