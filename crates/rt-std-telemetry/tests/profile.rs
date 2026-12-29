//! The profiles in the format of `pprof` (053 FR-013), read with the numbers of the fields of `profile.proto`.

use std::collections::HashMap;

use rt_deflate::gzip::decompress;
use rt_std_telemetry::profile::{Line, Stack, Taken, pprof};

/// A field of a message: its number, and its number or its bytes.
#[derive(Clone, Debug)]
enum Value {
    Number(u64),
    Bytes(Vec<u8>),
}

fn varint(bytes: &mut &[u8]) -> u64 {
    let (mut number, mut shift) = (0, 0);
    loop {
        let (first, rest) = bytes.split_first().expect("a whole number");
        *bytes = rest;
        number |= u64::from(first & 0x7f) << shift;
        shift += 7;
        if first & 0x80 == 0 {
            return number;
        }
    }
}

fn fields(mut bytes: &[u8]) -> Vec<(u64, Value)> {
    let mut all = Vec::new();
    while !bytes.is_empty() {
        let tag = varint(&mut bytes);
        let value = match tag & 7 {
            0 => Value::Number(varint(&mut bytes)),
            2 => {
                let length = usize::try_from(varint(&mut bytes)).expect("a length");
                let (own, rest) = bytes.split_at(length);
                bytes = rest;
                Value::Bytes(own.to_vec())
            }
            other => panic!("a profile has no field of the type {other}"),
        };
        all.push((tag >> 3, value));
    }
    all
}

/// The numbers of `field`.
fn numbers(message: &[(u64, Value)], field: u64) -> Vec<u64> {
    let own = message.iter().filter(|(number, _)| *number == field);
    own.map(|(_, value)| if let Value::Number(number) = value { *number } else { panic!("{field}") }).collect()
}

/// The messages of `field`.
fn messages(message: &[(u64, Value)], field: u64) -> Vec<Vec<(u64, Value)>> {
    let own = message.iter().filter(|(number, _)| *number == field);
    own.map(|(_, value)| if let Value::Bytes(bytes) = value { fields(bytes) } else { panic!("{field}") }).collect()
}

fn texts(message: &[(u64, Value)]) -> Vec<String> {
    let own = message.iter().filter(|(number, _)| *number == 6);
    let text = |value: &Value| if let Value::Bytes(text) = value { text.clone() } else { panic!("a text") };
    own.map(|(_, value)| String::from_utf8(text(value)).expect("a text")).collect()
}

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

fn profile() -> Vec<(u64, Value)> {
    let stacks = [
        Stack { core: 0, addresses: &[10, 20, 900, 901], count: 3 },
        Stack { core: 1, addresses: &[900, 20], count: 1 },
    ];
    fields(&decompress(&pprof(&stacks, TAKEN, lines)).expect("gzip"))
}

#[test]
fn a_sample_has_its_stack_its_time_and_its_core() {
    let profile = profile();
    let texts = texts(&profile);
    assert_eq!(texts[0], "");
    let text = |number: u64| texts[usize::try_from(number).expect("a place")].as_str();
    let functions: HashMap<u64, &str> =
        messages(&profile, 5).iter().map(|function| (numbers(function, 1)[0], text(numbers(function, 2)[0]))).collect();
    let places: HashMap<u64, Vec<(&str, u64)>> = messages(&profile, 4)
        .iter()
        .map(|place| {
            let lines = messages(place, 4);
            let lines = lines.iter().map(|line| (functions[&numbers(line, 1)[0]], numbers(line, 2)[0])).collect();
            (numbers(place, 1)[0], lines)
        })
        .collect();
    let samples: Vec<_> = messages(&profile, 2)
        .iter()
        .map(|sample| {
            let stack: Vec<_> = numbers(sample, 1).iter().flat_map(|place| places[place].clone()).collect();
            let label = &messages(sample, 3)[0];
            assert_eq!(text(numbers(label, 1)[0]), "core");
            (stack, numbers(sample, 2), numbers(label, 3)[0])
        })
        .collect();
    let native = ("<native>", 0);
    assert_eq!(
        samples,
        [
            (vec![("inner", 3), ("outer", 7), ("main", 9), native], vec![3, 30_000_000], 0),
            (vec![native, ("main", 9)], vec![1, 10_000_000], 1),
        ]
    );
}

#[test]
fn a_profile_says_what_its_numbers_are() {
    let profile = profile();
    let texts = texts(&profile);
    let kinds = |field| -> Vec<[String; 2]> {
        let kinds = messages(&profile, field);
        let text = |number: u64| texts[usize::try_from(number).expect("a place")].clone();
        kinds.iter().map(|kind| [text(numbers(kind, 1)[0]), text(numbers(kind, 2)[0])]).collect()
    };
    assert_eq!(kinds(1), [["samples", "count"], ["cpu", "nanoseconds"]]);
    assert_eq!(kinds(11), [["cpu", "nanoseconds"]]);
    assert_eq!([9, 10, 12].map(|field| numbers(&profile, field)[0]), [TAKEN.start, TAKEN.nanos, 10_000_000]);
    let unique: std::collections::HashSet<&String> = texts.iter().collect();
    assert_eq!(unique.len(), texts.len());
}
