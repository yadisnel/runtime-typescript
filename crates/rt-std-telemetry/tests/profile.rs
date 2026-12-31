//! The profiles in the format of `pprof`. The one of a server under load is in `e2e/tests/profile.rs`.

#[path = "support/pprof.rs"]
mod read;

use read::{Profile, Sample};
use rt_std_telemetry::profile::{Line, Stack, Taken, pprof};

const TAKEN: Taken = Taken { start: 1_700_000_000_000_000_000, nanos: 2_000_000_000, hertz: 100 };

fn lines(address: usize) -> Vec<Line<'static>> {
    let line = |function, line| Line { function, file: "src/main.ts", line };
    match address {
        // `inner` is inlined in `outer`.
        10 => vec![line("inner", 3), line("outer", 7)],
        20 => vec![line("main", 9)],
        _ => Vec::new(),
    }
}

fn profile() -> Profile {
    let stacks = [
        Stack { core: 0, addresses: &[10, 20, 900, 901], count: 3 },
        Stack { core: 1, addresses: &[900, 20], count: 1 },
    ];
    Profile::read(&pprof(&stacks, TAKEN, lines))
}

#[test]
fn a_sample_has_its_stack_its_time_and_its_core() {
    let sample = |stack: &[(&str, u64)], numbers: [u64; 2], core| Sample {
        stack: stack.iter().map(|(name, line)| ((*name).to_owned(), *line)).collect(),
        numbers: numbers.to_vec(),
        core,
    };
    let native = ("<native>", 0);
    assert_eq!(
        profile().samples(),
        [
            sample(&[("inner", 3), ("outer", 7), ("main", 9), native], [3, 30_000_000], 0),
            sample(&[native, ("main", 9)], [1, 10_000_000], 1),
        ]
    );
}

#[test]
fn a_profile_says_what_its_numbers_are() {
    let profile = profile();
    assert_eq!(profile.kinds(1), [["samples", "count"], ["cpu", "nanoseconds"]]);
    assert_eq!(profile.kinds(11), [["cpu", "nanoseconds"]]);
    assert_eq!([9, 10, 12].map(|field| profile.number(field)), [TAKEN.start, TAKEN.nanos, 10_000_000]);
}
