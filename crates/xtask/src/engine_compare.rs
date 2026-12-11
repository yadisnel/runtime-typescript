//! `cargo xtask engine-compare` (002 T032, SC-001): every micro-benchmark of `rt-engine` against the same benchmark of
//! `TeselaDB`'s engine at the commit the copy came from. The engine of `TeselaDB` is taken from that commit with
//! `git archive` into `.engine-compare/`, built as a workspace of its own with the toolchain and the release profile of
//! rt, and both engines run each benchmark in turn for three rounds. A test fails when even the fastest round of rt is
//! slower than the slowest round of `TeselaDB`: slower outside the spread of the rounds.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::json;
use crate::strict_suite::at;

/// The micro-benchmarks compared (SC-001).
pub const BENCHES: [&str; 9] = [
    "smp_submit_to_perf",
    "allocator_perf",
    "coroutine_perf",
    "future_util_perf",
    "fstream_perf",
    "container_perf",
    "fair_queue_perf",
    "http_client_perf",
    "syscall_handoff_perf",
];
/// The `TeselaDB` commit the engine was copied from (`docs/origin.md`).
pub const TESELADB_COMMIT: &str = "a89358192";
/// The folder, in the repository and ignored by git, where the engine of `TeselaDB` is staged.
pub const STAGE_DIR: &str = ".engine-compare";
/// The plaintext server on the engine of `TeselaDB` (SC-003), built in the stage as the crate `plaintext`.
pub const PLAINTEXT_SERVER: &str = "bench/scenarios/engine-plaintext/teseladb_server.rs";
/// The manifest of the staged crate `plaintext`.
const PLAINTEXT_MANIFEST: &str = "[package]\nname = \"plaintext\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n\
[dependencies]\nteseladb = { path = \"../crates/teseladb-engine\" }\n";
/// The package name of the engine of `TeselaDB`.
pub const TESELADB_PACKAGE: &str = "teseladb";
/// The rounds of each benchmark per engine.
pub const ROUNDS: usize = 3;
/// The arguments every benchmark runs with, the same for both engines.
pub const BENCH_ARGS: [&str; 6] = ["--smp", "2", "--memory", "1G", "--runs", "5"];

/// The medians of one run of a benchmark, in nanoseconds per iteration, by test name.
pub type Medians = BTreeMap<String, f64>;

/// Reads the medians from the `--json-output` file of a benchmark: `{"results": {"test": {"median": n, ...}}}`.
///
/// # Errors
///
/// A text that is not that shape.
pub fn parse_medians(text: &str) -> Result<Medians, String> {
    let value = json::parse(text)?;
    let Some(json::Value::Object(results)) = value.get("results") else {
        return Err("no `results` object".to_owned());
    };
    results
        .iter()
        .map(|(test, fields)| {
            fields
                .get("median")
                .and_then(json::Value::as_f64)
                .map(|m| (test.clone(), m))
                .ok_or(format!("`{test}` has no median"))
        })
        .collect()
}

/// One test of one benchmark: the median of each round of each engine.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    /// `benchmark/test`.
    pub test: String,
    /// The rounds of rt.
    pub rt: Vec<f64>,
    /// The rounds of `TeselaDB`.
    pub teseladb: Vec<f64>,
}

impl Comparison {
    /// Whether rt is slower outside the spread: its fastest round is slower than the slowest round of `TeselaDB`.
    #[must_use]
    pub fn rt_is_slower(&self) -> bool {
        let fastest_rt = self.rt.iter().copied().fold(f64::INFINITY, f64::min);
        let slowest_teseladb = self.teseladb.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        fastest_rt > slowest_teseladb
    }
}

/// The comparisons of benchmark `bench` from the rounds of both engines.
///
/// # Errors
///
/// A test that one engine ran and the other did not, or a round without a test.
pub fn compare(bench: &str, rt: &[Medians], teseladb: &[Medians]) -> Result<Vec<Comparison>, String> {
    let Some(first) = rt.first() else {
        return Err(format!("{bench}: no round of rt"));
    };
    let mut out = Vec::new();
    for test in first.keys() {
        let rounds = |side: &[Medians], who: &str| -> Result<Vec<f64>, String> {
            side.iter()
                .map(|round| round.get(test).copied().ok_or(format!("{bench}/{test}: a round of {who} lacks it")))
                .collect()
        };
        out.push(Comparison {
            test: format!("{bench}/{test}"),
            rt: rounds(rt, "rt")?,
            teseladb: rounds(teseladb, "TeselaDB")?,
        });
    }
    if let Some(extra) = teseladb.iter().flat_map(BTreeMap::keys).find(|test| !first.contains_key(*test)) {
        return Err(format!("{bench}/{extra}: TeselaDB runs it and rt does not"));
    }
    Ok(out)
}

/// The spread of `rounds`: the fastest and the slowest.
fn spread(rounds: &[f64]) -> (f64, f64) {
    let low = rounds.iter().copied().fold(f64::INFINITY, f64::min);
    let high = rounds.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (low, high)
}

/// The table of the comparisons, in nanoseconds per iteration.
#[must_use]
pub fn report(comparisons: &[Comparison]) -> String {
    let mut out = String::from("test | rt (fastest-slowest ns) | TeselaDB (fastest-slowest ns) | result\n");
    for c in comparisons {
        let ((rl, rh), (tl, th)) = (spread(&c.rt), spread(&c.teseladb));
        let verdict = if c.rt_is_slower() { "rt slower" } else { "ok" };
        let _ = writeln!(out, "{} | {rl:.1}-{rh:.1} | {tl:.1}-{th:.1} | {verdict}", c.test);
    }
    out
}

/// The workspace manifest of the staged engine: the engine and the plaintext server, with the profiles of rt's
/// `manifest`.
#[must_use]
pub fn stage_manifest(manifest: &str) -> String {
    let mut out =
        String::from("[workspace]\nmembers = [\"crates/teseladb-engine\", \"plaintext\"]\nresolver = \"3\"\n");
    let mut in_profile = false;
    for line in manifest.lines() {
        if line.starts_with('[') {
            in_profile = line.starts_with("[profile.");
        }
        if in_profile {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The executables that `cargo bench --no-run` reports on its error stream, by benchmark name.
#[must_use]
pub fn executables(stderr: &str) -> BTreeMap<String, PathBuf> {
    stderr
        .lines()
        .filter_map(|line| line.trim().strip_prefix("Executable "))
        .filter_map(|rest| {
            let (source, path) = rest.split_once(" (")?;
            let name = Path::new(source.trim()).file_stem()?.to_str()?.to_owned();
            Some((name, PathBuf::from(path.trim_end_matches(')'))))
        })
        .collect()
}

/// Takes the engine of `TeselaDB` at [`TESELADB_COMMIT`] from the checkout `teseladb` into `root/STAGE_DIR`.
///
/// # Errors
///
/// A failed `git archive`, `tar` or write.
pub fn stage(root: &Path, teseladb: &Path) -> Result<PathBuf, String> {
    stage_at(root, teseladb, TESELADB_COMMIT)
}

/// [`stage`] at `commit` of the checkout `teseladb`.
///
/// # Errors
///
/// A failed `git archive`, `tar` or write.
pub fn stage_at(root: &Path, teseladb: &Path, commit: &str) -> Result<PathBuf, String> {
    let stage = root.join(STAGE_DIR);
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(at(&stage))?;
    let archive = stage.join("engine.tar");
    let archived = Command::new("git")
        .arg("-C")
        .arg(teseladb)
        .args(["archive", "-o"])
        .arg(&archive)
        .args([commit, "crates/teseladb-engine"])
        .stderr(Stdio::null())
        .status()
        .map_err(at(teseladb))?;
    let extracted = archived.success()
        && Command::new("tar").arg("-xf").arg(&archive).arg("-C").arg(&stage).status().is_ok_and(|s| s.success());
    let _ = std::fs::remove_file(&archive);
    if !extracted {
        return Err(format!("the engine of {} at {commit} could not be extracted", teseladb.display()));
    }
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| format!("Cargo.toml: {e}"))?;
    let staged_manifest = stage.join("Cargo.toml");
    std::fs::write(&staged_manifest, stage_manifest(&manifest)).map_err(at(&staged_manifest))?;
    let server =
        std::fs::read_to_string(root.join(PLAINTEXT_SERVER)).map_err(|e| format!("{PLAINTEXT_SERVER}: {e}"))?;
    let plaintext = stage.join("plaintext");
    std::fs::create_dir_all(plaintext.join("src")).map_err(at(&plaintext))?;
    std::fs::write(plaintext.join("Cargo.toml"), PLAINTEXT_MANIFEST).map_err(at(&plaintext))?;
    std::fs::write(plaintext.join("src/main.rs"), server).map_err(at(&plaintext))?;
    Ok(stage)
}

/// Builds the benchmarks of one engine and returns their executables.
fn build(
    cargo: &Path,
    root: &Path,
    package: &str,
    manifest: &Path,
    target_dir: &Path,
) -> Result<BTreeMap<String, PathBuf>, String> {
    let mut command = Command::new(cargo);
    command
        .current_dir(root)
        .args(["bench", "--no-run", "--offline", "-p", package])
        .arg("--manifest-path")
        .arg(manifest);
    for bench in BENCHES {
        command.args(["--bench", bench]);
    }
    let output = command.env("CARGO_TARGET_DIR", target_dir).output().map_err(|e| format!("cargo bench: {e}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return Err(format!("the benchmarks of {package} did not build:\n{stderr}"));
    }
    let found = executables(&stderr);
    match BENCHES.iter().find(|bench| !found.contains_key(**bench)) {
        Some(missing) => Err(format!("{package} has no benchmark {missing}")),
        None => Ok(found),
    }
}

/// Runs one benchmark executable once and returns its medians.
fn run_once(exe: &Path, output: &Path) -> Result<Medians, String> {
    // Every run writes the same file: one that writes nothing must not read the result of the run before it.
    let _ = std::fs::remove_file(output);
    let status = Command::new(exe).args(BENCH_ARGS).arg("--json-output").arg(output).stdout(Stdio::null()).status();
    if !status.map_err(at(exe))?.success() {
        return Err(format!("{} failed", exe.display()));
    }
    parse_medians(&std::fs::read_to_string(output).map_err(at(output))?)
}

/// Builds both engines in `stage`, runs the rounds, prints the table and fails when rt is slower outside the spread.
///
/// # Errors
///
/// A build or a run that fails, and a test where rt is slower.
pub fn run(root: &Path, stage: &Path) -> Result<(), String> {
    run_with(Path::new("cargo"), root, stage)
}

/// [`run`] with the program `cargo` for the builds.
///
/// # Errors
///
/// As [`run`].
pub fn run_with(cargo: &Path, root: &Path, stage: &Path) -> Result<(), String> {
    let rt = build(cargo, root, "rt-engine", &root.join("Cargo.toml"), &root.join("target"))?;
    let teseladb =
        build(cargo, root, TESELADB_PACKAGE, &stage.join("Cargo.toml"), &root.join("target/engine-compare"))?;
    let output = root.join("target/engine-compare/result.json");
    let mut comparisons = Vec::new();
    for bench in BENCHES {
        let (mut rt_rounds, mut teseladb_rounds) = (Vec::new(), Vec::new());
        for _ in 0..ROUNDS {
            rt_rounds.push(run_once(&rt[bench], &output)?);
            teseladb_rounds.push(run_once(&teseladb[bench], &output)?);
        }
        comparisons.extend(compare(bench, &rt_rounds, &teseladb_rounds)?);
    }
    print!("{}", report(&comparisons));
    let slower: Vec<&str> = comparisons.iter().filter(|c| c.rt_is_slower()).map(|c| c.test.as_str()).collect();
    if slower.is_empty() { Ok(()) } else { Err(format!("rt is slower outside the spread in {}", slower.join(", "))) }
}
