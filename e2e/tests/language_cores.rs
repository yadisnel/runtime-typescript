//! `console`, `setTimeout` and `Math.random` in a program whose cores all use them at once.

#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use rt_e2e::toolchain::{Toolchain, done};

const CORES: usize = 4;
/// What each core of the program does.
const LINES: usize = 500;
const TIMERS: usize = 20;
const NUMBERS: usize = 8;
/// How many times the program runs: the order between the cores changes from one to another.
const RUNS: usize = 10;

fn own<'a>(lines: &[&'a str], what: &str, core: usize) -> Vec<&'a str> {
    let start = format!("{what} {core} ");
    lines.iter().filter_map(|line| line.strip_prefix(&start)).collect()
}

// covers 019/FR-015
#[test]
fn the_cores_do_not_mix_their_lines_their_timers_nor_their_random_numbers() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("language-cores", &folder.join("language-cores"));
    let filling = "·".repeat(300);
    let mut seen = BTreeSet::new();
    for _ in 0..RUNS {
        let output = done(Command::new(&program).env("RT_CORES", CORES.to_string()));
        let text = String::from_utf8(output.stdout).expect("whole characters");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), CORES * (LINES + 2), "a line for each call");
        for core in 0..CORES {
            let expected: Vec<String> = (0..LINES).map(|line| format!("{line} {filling} end")).collect();
            assert_eq!(own(&lines, "line", core), expected, "the lines of a core are whole and in order");
            assert_eq!(own(&lines, "timers", core), [format!("{TIMERS} {core}")], "a timer runs on its core");
            let [numbers] = own(&lines, "random", core)[..] else { panic!("no numbers of the core {core}") };
            let numbers: Vec<&str> = numbers.split(' ').collect();
            assert_eq!(numbers.len(), NUMBERS);
            assert!(numbers.iter().all(|number| number.parse().is_ok_and(|n: f64| (0.0..1.0).contains(&n))));
            // No core has a number of another one, nor of a run before.
            seen.extend(numbers.into_iter().map(str::to_owned));
        }
    }
    assert_eq!(seen.len(), RUNS * CORES * NUMBERS);
}
