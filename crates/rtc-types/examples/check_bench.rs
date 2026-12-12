//! The checker measured on `examples/modules-200` (007 T022, SC-003): a full check of its 200 modules, and the work
//! after a change inside a function body: the program checked again and the summaries of 007 T020 compared, which
//! leave every importer as it was. Until the driver rechecks only the affected modules (018), that is an upper
//! bound of the incremental check. Each measure runs once to warm up, then `--rounds` times; the output is one JSON
//! object with the median, the spread and every round in milliseconds, which `bench/scenarios/type-check/run.sh`
//! records.
//!
//! `cargo run --release -p rtc-types --example check_bench -- [--rounds N]`

use std::path::{Path, PathBuf};
use std::time::Instant;

use rtc_types::summary::{affected, summaries};
use rtc_types::{File, check};

fn sources(dir: &Path, root: &Path, out: &mut Vec<(String, String)>) {
    let mut entries: Vec<PathBuf> =
        std::fs::read_dir(dir).expect("the example").map(|e| e.expect("an entry").path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, root, out);
        } else if path.extension().is_some_and(|e| e == "ts" || e == "tsx") {
            let name = path.strip_prefix(root).expect("inside").to_string_lossy().replace('\\', "/");
            out.push((name, std::fs::read_to_string(&path).expect("a source")));
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rounds = args
        .iter()
        .position(|a| a == "--rounds")
        .and_then(|i| args.get(i + 1))
        .map_or(10, |r| r.parse().expect("a number"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/modules-200/src");
    let mut files = Vec::new();
    sources(&root, &root, &mut files);
    let inputs: Vec<File<'_>> = files.iter().map(|(n, t)| File { name: n, text: t }).collect();
    let before = summaries(&check(&inputs).program);
    // A change inside the body of the first library module's first function.
    let changed = files.iter().position(|(n, _)| n.starts_with("lib/")).expect("a library module");
    let mut edited = files.clone();
    edited[changed].1 = edited[changed].1.replacen("return ", "return 0 + ", 1);
    let edited_inputs: Vec<File<'_>> = edited.iter().map(|(n, t)| File { name: n, text: t }).collect();
    let mut full = Vec::new();
    let mut incremental = Vec::new();
    let mut rechecked = 0;
    for round in 0..=rounds {
        let started = Instant::now();
        let checked = check(&inputs);
        let full_time = started.elapsed();
        let started = Instant::now();
        let after_check = check(&edited_inputs);
        let after = summaries(&after_check.program);
        let files_to_check = affected(&before, &after, &[changed]);
        let incremental_time = started.elapsed();
        rechecked = files_to_check.len();
        assert!(checked.diagnostics.len() < usize::MAX);
        if round > 0 {
            full.push(full_time.as_micros());
            incremental.push(incremental_time.as_micros());
        }
    }
    println!(
        "{{\"modules\": {}, \"full\": {}, \"incremental\": {}, \"rechecked_modules\": {rechecked}}}",
        files.len(),
        spread(&full),
        spread(&incremental)
    );
}

/// The rounds in milliseconds with their median, minimum and maximum, as JSON.
fn spread(rounds: &[u128]) -> String {
    let mut sorted: Vec<f64> =
        rounds.iter().map(|us| f64::from(u32::try_from(*us).unwrap_or(u32::MAX)) / 1000.0).collect();
    sorted.sort_by(f64::total_cmp);
    let median = sorted.get(sorted.len() / 2).copied().unwrap_or_default();
    let (min, max) = (sorted.first().copied().unwrap_or_default(), sorted.last().copied().unwrap_or_default());
    format!("{{\"median\": {median:.3}, \"min\": {min:.3}, \"max\": {max:.3}, \"rounds_ms\": {sorted:?}}}")
}
