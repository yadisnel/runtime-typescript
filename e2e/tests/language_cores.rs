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
/// The constant of the program with `as const`.
const TABLE: [f64; 3] = [917.0625, 311.03125, 58.015_625];
/// The type of a segment that is loaded, and the flag of one that can be written.
const LOAD: u32 = 1;
const WRITE: u32 = 2;
/// How many times the program runs: the order between the cores changes from one to another.
const RUNS: usize = 10;

fn own<'a>(lines: &[&'a str], what: &str, core: usize) -> Vec<&'a str> {
    let start = format!("{what} {core} ");
    lines.iter().filter_map(|line| line.strip_prefix(&start)).collect()
}

/// Whether the byte `at` of an ELF file of 64 bits is in a segment that is loaded with permission to write.
fn is_writable(file: &[u8], at: usize) -> bool {
    let word = |at: usize| u64::from_le_bytes(file[at..at + 8].try_into().expect("eight bytes"));
    let half = |at: usize| u16::from_le_bytes(file[at..at + 2].try_into().expect("two bytes"));
    let small = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().expect("four bytes"));
    let place = |at: usize| usize::try_from(word(at)).expect("a place of the file");
    let (headers, size, count) = (place(32), usize::from(half(54)), usize::from(half(56)));
    let mut loaded = (0..count).map(|n| headers + n * size).filter(|header| small(*header) == LOAD);
    let holds = |header: &usize| (place(header + 8)..place(header + 8) + place(header + 32)).contains(&at);
    let segment = loaded.find(holds).expect("a segment that is loaded");
    small(segment + 4) & WRITE != 0
}

// covers 019/FR-015, 003/FR-016
#[test]
fn the_cores_do_not_mix_their_lines_their_timers_nor_their_random_numbers() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("language-cores", &folder.join("language-cores"));
    let table: Vec<u8> = TABLE.iter().flat_map(|number| number.to_le_bytes()).collect();
    let executable = std::fs::read(&program).expect("the executable");
    let found: Vec<usize> = (0..executable.len()).filter(|at| executable[*at..].starts_with(&table)).collect();
    let [at] = found[..] else { panic!("the table is at {found:?}") };
    assert!(!is_writable(&executable, at), "the table is in a segment that the program can write");
    let filling = "·".repeat(300);
    let mut seen = BTreeSet::new();
    for _ in 0..RUNS {
        let output = done(Command::new(&program).env("RT_CORES", CORES.to_string()));
        let text = String::from_utf8(output.stdout).expect("whole characters");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), CORES * (LINES + 3), "a line for each call");
        for core in 0..CORES {
            let expected: Vec<String> = (0..LINES).map(|line| format!("{line} {filling} end")).collect();
            assert_eq!(own(&lines, "line", core), expected, "the lines of a core are whole and in order");
            assert_eq!(own(&lines, "timers", core), [format!("{TIMERS} {core}")], "a timer runs on its core");
            assert_eq!(own(&lines, "table", core), [TABLE.iter().sum::<f64>().to_string()]);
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
