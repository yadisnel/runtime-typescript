//! `rt test`: the tests of the project, each file in a process of its own (055 FR-002).

use std::path::Path;
use std::time::Instant;

use rt_project::pool::Threads;
use rt_project::project::Project;
use rt_std_browser::database::KEY;
use rt_std_browser::service::{self, Service};

use crate::args::Invocation;
use crate::cmd::check::without_project;
use crate::cmd::project;
use crate::commands::{Output, exit};
use crate::watch;

pub mod coverage;
pub mod coverage_report;
pub mod pages;
pub mod program;
pub mod records;
pub mod report;
pub mod results;
pub mod route;
pub mod runs;
pub mod snapshots;

use pages::{Place, settled};
use program::{Kind, Program, program};
use records::Problem;
use results::{Follower, Results};
use snapshots::{Changes, Snapshots, difference, path_of};

/// The seeds go up to here: a person copies one from a screen.
const SEEDS: u32 = 1_000_000_000;

/// Runs the tests, once or after each change.
pub fn run(invocation: &Invocation) -> Output {
    if invocation.has("--watch") { watch::repeat(invocation, || once(invocation)) } else { once(invocation) }
}

/// What is asked of every process.
struct Asked<'a> {
    seed: String,
    filter: &'a str,
    tags: &'a str,
    update: bool,
}

/// What a file gave.
#[derive(Clone, Debug)]
pub struct FileRun {
    /// Its path in the project.
    pub path: String,
    /// Its tests.
    pub results: Results,
    /// What its snapshots change.
    pub changes: Changes,
}

fn once(invocation: &Invocation) -> Output {
    let asked = match asked(invocation) {
        Ok(asked) => asked,
        Err(message) => return Output::error(&message, exit::USAGE),
    };
    let project = match project(invocation) {
        Ok(project) => project,
        Err(error) => return without_project(invocation, error),
    };
    let kind = if invocation.has("--doc") { Kind::Examples } else { Kind::Tests };
    let (program, said) = match program(invocation, &project, kind) {
        Ok(made) => made,
        Err(output) => return output,
    };
    let service = match Service::open(project.manifest.text(KEY)) {
        Ok(service) => service,
        Err(error) => return Output::error(&format!("cannot listen in this machine: {error}"), exit::ENVIRONMENT),
    };
    let start = Instant::now();
    let files = runs::at_once(&program.files, Threads::of(invocation.value("--cores")).0, |path| {
        file(&project, (&program, &service), path, &asked)
    });
    let failures: usize = files.iter().map(|file| file.results.failures()).sum();
    let ran: usize = files.iter().map(|file| file.results.tests.len()).sum();
    let mut output = if invocation.has("--json") {
        Output::text(report::json(&files, &asked.seed))
    } else {
        Output::text(report::text(&files, &asked.seed, start.elapsed()))
    };
    if let Some(places) = &program.places {
        match covered(&project, places, &files) {
            // The JSON of the results stays one value.
            Ok(told) if invocation.has("--json") => output.err.push_str(&told),
            Ok(told) => output.out.push_str(&told),
            Err(message) => return Output::error(&message, exit::ENVIRONMENT),
        }
    }
    // A pattern that no test has is a mistake: the tests that somebody wants to run did not.
    if ran == 0 && failures == 0 {
        output.err.push_str("error: no test has run\n");
    }
    output.code = if failures > 0 || ran == 0 { exit::FAILURE } else { exit::SUCCESS };
    Output { err: said.err + &output.err, ..output }
}

/// Writes what the files ran of the code of the project, and says how much it is.
fn covered(project: &Project, places: &Path, files: &[FileRun]) -> Result<String, String> {
    let starts = std::fs::read_to_string(places).map_err(|error| format!("cannot read the places: {error}"))?;
    let mut counts = coverage::Counts::new();
    for file in files {
        coverage::add(&mut counts, &file.results.cover);
    }
    let files = coverage::files(project, &starts, &counts)?;
    let folder = project.folder.join(coverage_report::FOLDER);
    let written = coverage_report::write(&folder, &files);
    written.map_err(|error| format!("cannot write in `{}`: {error}", folder.display()))?;
    Ok(coverage_report::text(&files))
}

fn asked(invocation: &Invocation) -> Result<Asked<'_>, String> {
    let seed = match invocation.value("--seed") {
        Some(seed) => {
            let number = seed.parse::<u32>().ok().filter(|seed| (1..=SEEDS).contains(seed));
            number.ok_or_else(|| format!("`--seed` takes a number from 1 to {SEEDS}, not `{seed}`"))?
        }
        None => random_seed(),
    };
    Ok(Asked {
        seed: seed.to_string(),
        filter: invocation.value("--filter").unwrap_or_default(),
        tags: invocation.value("--tags").unwrap_or_default(),
        update: invocation.has("-u"),
    })
}

/// A seed that nobody chose. The time is enough: it only has to be another one the next time.
fn random_seed() -> u32 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |now| (now.as_secs() ^ u64::from(now.subsec_nanos())) % u64::from(SEEDS))
        .try_into()
        .map_or(1, |seed: u32| seed + 1)
}

/// Runs a file and compares its snapshots.
fn file(project: &Project, (program, service): (&Program, &Service), path: &str, asked: &Asked<'_>) -> FileRun {
    let arguments = [path, &asked.seed, asked.filter, asked.tags];
    let mut follower = Follower::default();
    let mut command = runs::command(&program.executable, &project.folder, &arguments);
    command.env(service::VARIABLE, service.place());
    let mut results = match runs::run(command, &mut follower) {
        Ok((end, errors)) => follower.finish(&end, &errors),
        Err(error) => {
            let text = format!("cannot run `{}`: {error}", program.executable.display());
            of_file(Problem { text, ..Problem::default() })
        }
    };
    // A file that did not run whole says nothing of the snapshots that it did not take.
    let is_whole = asked.filter.is_empty() && asked.tags.is_empty() && results.others.is_empty();
    let changes = compared(&path_of(&project.folder.join(path)), &mut results, asked.update, is_whole);
    let changes = changes.unwrap_or_else(|problem| {
        results.others.extend(of_file(Problem { text: problem, ..Problem::default() }).others);
        Changes::default()
    });
    let place = Place { project: &project.folder, tests: path };
    let (images, problems) = settled(place, &std::mem::take(&mut results.pages), asked.update);
    for (name, problem) in problems {
        match results.tests.iter_mut().find(|test| test.name == name) {
            Some(test) => test.problems.push(problem),
            None => results.others.push((name, problem)),
        }
    }
    let changes = Changes {
        added: changes.added + images.added,
        updated: changes.updated + images.updated,
        removed: changes.removed,
    };
    FileRun { path: path.to_owned(), results, changes }
}

fn of_file(problem: Problem) -> Results {
    Results { others: vec![(results::FILE.to_owned(), problem)], ..Results::default() }
}

/// Compares the snapshots of a file with the ones in `path`, which it writes when they change; a test that has another
/// text fails.
fn compared(path: &Path, results: &mut Results, update: bool, is_whole: bool) -> Result<Changes, String> {
    let kept = Snapshots::read(path)?;
    if !update {
        for (name, text) in &results.snapshots {
            let Some(old) = kept.other_than(name, text) else { continue };
            let problem = Problem {
                text: format!(
                    "the snapshot {name:?} is another one (`rt test -u` writes it)\n{}",
                    difference(old, text)
                ),
                stack: String::new(),
            };
            // The name of a snapshot begins with that of its test; one test may begin as another.
            let test = results.tests.iter_mut().filter(|test| name.starts_with(&format!("{} > ", test.name)));
            match test.max_by_key(|test| test.name.len()) {
                Some(test) => test.problems.push(problem),
                None => results.others.push((name.clone(), problem)),
            }
        }
    }
    let (next, changes) = kept.with(&results.snapshots, update, is_whole);
    if next != kept {
        next.write(path).map_err(|error| format!("cannot write `{}`: {error}", path.display()))?;
    }
    Ok(changes)
}
