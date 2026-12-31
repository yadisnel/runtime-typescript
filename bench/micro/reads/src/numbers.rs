//! The sum of `main.ts` in Rust: the nanoseconds of a number in each round.

use std::hint::black_box;
use std::time::Instant;

const ROUNDS: usize = 7;
const NUMBERS: usize = 10_000_000;

fn sum(bytes: &[u8]) -> f64 {
    let (numbers, _) = bytes.as_chunks::<4>();
    numbers.iter().map(|number| f64::from(u32::from_le_bytes(*number))).sum()
}

fn main() {
    let bytes: Vec<u8> = (0..NUMBERS * 4).map(|place| u8::try_from(place * 31 % 251).expect("a byte")).collect();
    black_box(sum(black_box(&bytes)));
    let rounds: Vec<String> = (0..ROUNDS)
        .map(|_| {
            let begin = Instant::now();
            black_box(sum(black_box(&bytes)));
            (begin.elapsed().as_secs_f64() * 1e9 / NUMBERS as f64).to_string()
        })
        .collect();
    println!("{{\"u32le\":[{}]}}", rounds.join(","));
}
