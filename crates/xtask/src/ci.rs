//! `cargo xtask ci`: the gates in order, stopping at the first failure.

use std::fmt::Write as _;
use std::time::Instant;

/// Every gate with its arguments, in the order in which they run.
pub const FULL: &[(&str, &[&str])] = &[
    ("fmt", &[]),
    ("lint", &[]),
    ("check-deps", &[]),
    ("test", &[]),
    ("programs", &[]),
    ("coverage", &["--min", "95"]),
    ("fuzz", &["--all", "--time", "60"]),
    ("strict-suite", &[]),
    ("strict-suite", &["--suite", "lang"]),
    // The same programs with the code of LLVM. `differential` compares both builds already.
    ("strict-suite", &["--release"]),
    ("strict-suite", &["--suite", "lang", "--release"]),
    ("test262", &["--release"]),
    ("differential", &[]),
    ("differential", &["--generate", "10000"]),
    ("bench-reference", &[]),
];

/// Number of gates of `--quick`: format, lint, `check-deps` and tests.
pub const QUICK_LEN: usize = 4;

/// Result of one gate.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// Gate name.
    pub name: &'static str,
    /// Wall time in seconds.
    pub seconds: f64,
    /// Failure message, `None` when the gate passed.
    pub error: Option<String>,
}

/// Runs `gates` with `run`, stopping after the first failure.
pub fn run(
    gates: &[(&'static str, &[&str])],
    mut run: impl FnMut(&str, &[&str]) -> Result<(), String>,
) -> Vec<Outcome> {
    let mut outcomes = Vec::new();
    for (name, args) in gates {
        let start = Instant::now();
        let error = run(name, args).err();
        let failed = error.is_some();
        outcomes.push(Outcome { name, seconds: start.elapsed().as_secs_f64(), error });
        if failed {
            break;
        }
    }
    outcomes
}

/// One line per gate for the terminal.
#[must_use]
pub fn summary(outcomes: &[Outcome]) -> String {
    let mut out = String::new();
    for outcome in outcomes {
        let result = outcome.error.as_deref().map_or_else(|| "ok".to_owned(), |e| format!("FAILED: {e}"));
        let _ = writeln!(out, "{:<16} {:>8.1} s  {result}", outcome.name, outcome.seconds);
    }
    out
}

fn escape(text: &str) -> String {
    text.chars()
        .flat_map(|c| match c {
            '"' => vec!['\\', '"'],
            '\\' => vec!['\\', '\\'],
            '\n' => vec!['\\', 'n'],
            c if c.is_control() => format!("\\u{:04x}", u32::from(c)).chars().collect(),
            c => vec![c],
        })
        .collect()
}

/// The outcomes as the JSON of `target/xtask/ci.json`.
#[must_use]
pub fn json(outcomes: &[Outcome]) -> String {
    let gates: Vec<String> = outcomes
        .iter()
        .map(|o| {
            let error = o.error.as_deref().map_or_else(|| "null".to_owned(), |e| format!("\"{}\"", escape(e)));
            format!("{{\"name\":\"{}\",\"seconds\":{:.3},\"error\":{error}}}", o.name, o.seconds)
        })
        .collect();
    let ok = outcomes.iter().all(|o| o.error.is_none());
    format!("{{\"ok\":{ok},\"gates\":[{}]}}\n", gates.join(","))
}

#[cfg(test)]
mod tests {
    use super::{FULL, QUICK_LEN, json, run, summary};

    #[test]
    fn the_differential_gate_runs_the_corpora_and_the_generated_programs() {
        let gates = FULL.iter().filter(|(name, _)| *name == "differential");
        let arguments: Vec<&[&str]> = gates.map(|(_, arguments)| *arguments).collect();
        assert_eq!(arguments, [&[][..], &["--generate", "10000"]]);
    }

    #[test]
    fn every_program_compiles_in_the_whole_gate_and_not_in_the_quick_one() {
        let has = |gates: &[(&str, &[&str])]| gates.iter().any(|(name, _)| *name == "programs");
        assert!(has(FULL) && !has(&FULL[..QUICK_LEN]));
    }

    #[test]
    fn stops_after_the_first_failure_and_reports_it() {
        let mut seen = Vec::new();
        let outcomes = run(FULL, |name, _| {
            seen.push(name.to_owned());
            if name == "check-deps" { Err("bad \"lock\"\n".to_owned()) } else { Ok(()) }
        });
        assert_eq!(seen, ["fmt", "lint", "check-deps"]);
        assert_eq!(outcomes.len(), 3);
        assert!(summary(&outcomes).contains("FAILED: bad"));
        let text = json(&outcomes);
        assert!(text.starts_with("{\"ok\":false"));
        assert!(text.contains("bad \\\"lock\\\"\\n"));
    }

    #[test]
    fn quick_is_the_first_four_gates_in_order() {
        let names: Vec<&str> = FULL[..QUICK_LEN].iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["fmt", "lint", "check-deps", "test"]);
        let outcomes = run(&FULL[..QUICK_LEN], |_, _| Ok(()));
        assert!(json(&outcomes).starts_with("{\"ok\":true"));
        assert_eq!(super::escape("a\u{1}"), "a\\u0001");
    }
}
