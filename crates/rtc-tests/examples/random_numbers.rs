//! Writes a program of the corpus `differential/numbers` (004 T009): functions with loops over random operations on
//! `number` variables, the same ones for the same seed.
//!
//! ```text
//! cargo run -p rtc-tests --example random_numbers -- <seed> <functions> > crates/rtc-tests/differential/numbers/x.ts
//! ```
//!
//! Its `.out` is what `run()` gives in Node 24.

use std::fmt::Write as _;

const VARIABLES: [&str; 3] = ["a", "b", "c"];
/// Values at the edges of the integers a double and an `i32` hold.
const LITERALS: [&str; 16] = [
    "0",
    "1",
    "2",
    "3",
    "7",
    "10",
    "0.5",
    "-1",
    "-3",
    "255",
    "65536",
    "2147483647",
    "-2147483648",
    "4294967295",
    "9007199254740991",
    "1e-7",
];
const OPERATORS: [&str; 12] = ["+", "-", "*", "+", "-", "*", "/", "%", "&", "|", "^", "+"];
const SHIFTS: [&str; 3] = ["<<", ">>", ">>>"];
const COMPARISONS: [&str; 6] = ["<", "<=", ">", ">=", "===", "!=="];
const CALLS: [&str; 7] = ["Math.floor", "Math.trunc", "Math.abs", "Math.round", "Math.sign", "Math.ceil", "-"];
/// The headers of a loop, all with few turns. The last ones leave the integers.
const LOOPS: [&str; 7] = [
    "let i = 0; i < 9; i += 1",
    "let i = 8; i >= 0; i -= 1",
    "let i = 0; i < xs.length; i++",
    "let i = -4; i < 12; i += 3",
    "let i = xs.length - 1; i > 0; i -= 2",
    "let i = 0; i < 4; i += 0.5",
    "let i = 9007199254740986; i < 9007199254740991; i += 1",
];

/// A generator of numbers (`SplitMix64`).
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        usize::try_from((mixed ^ (mixed >> 31)) % limit as u64).unwrap_or(0)
    }

    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len())]
    }

    /// An expression. `inside` a loop it may read `i`.
    fn value(&mut self, depth: usize, inside: bool) -> String {
        let leaf = depth == 0;
        match self.below(if leaf { 4 } else { 9 }) {
            0 => self.of(&LITERALS).to_owned(),
            1 if inside => "i".to_owned(),
            1..=3 => self.of(&VARIABLES).to_owned(),
            4 => format!("{}({})", self.of(&CALLS), self.value(depth - 1, inside)),
            5 => format!("({} {} {})", self.value(depth - 1, inside), self.of(&SHIFTS), self.below(34)),
            6 => {
                let at = self.value(depth - 1, inside);
                format!("(xs[Math.abs({at}) % 5] ?? {})", self.of(&LITERALS))
            }
            _ => {
                let (left, right) = (self.value(depth - 1, inside), self.value(depth - 1, inside));
                format!("({left} {} {right})", self.of(&OPERATORS))
            }
        }
    }

    fn statement(&mut self, out: &mut String, indent: usize, inside: bool) {
        let pad = "  ".repeat(indent);
        let name = self.of(&VARIABLES);
        let line = match self.below(if indent > 3 { 4 } else { 6 }) {
            0 | 1 => format!("{name} = {};", self.value(2, inside)),
            2 => format!("{name} {}= {};", self.of(&["+", "-", "*", "%", "|", "&"]), self.value(1, inside)),
            3 => format!("{name}{};", self.of(&["++", "--"])),
            4 => {
                // Two literals would be an error of the checker, which knows their comparison.
                let (left, right) = (self.of(&VARIABLES), self.value(1, inside));
                let _ = writeln!(out, "{pad}if ({left} {} {right}) {{", self.of(&COMPARISONS));
                self.statement(out, indent + 1, inside);
                let _ = writeln!(out, "{pad}}} else {{");
                self.statement(out, indent + 1, inside);
                "}".to_owned()
            }
            _ => {
                let _ = writeln!(out, "{pad}for ({}) {{", self.of(&LOOPS));
                for _ in 0..=self.below(3) {
                    self.statement(out, indent + 1, true);
                }
                "}".to_owned()
            }
        };
        let _ = writeln!(out, "{pad}{line}");
    }

    fn function(&mut self, at: usize) -> String {
        let mut out = format!("function f{at}(xs: number[]): string {{\n");
        for name in VARIABLES {
            let _ = writeln!(out, "  let {name} = {};", self.of(&LITERALS));
        }
        let _ = writeln!(out, "  for ({}) {{", self.of(&LOOPS));
        for _ in 0..3 {
            self.statement(&mut out, 2, true);
        }
        out.push_str("  }\n");
        self.statement(&mut out, 1, false);
        out.push_str("  return shown([a, b, c]);\n}\n\n");
        out
    }
}

fn main() {
    let numbers: Vec<usize> = std::env::args().skip(1).filter_map(|argument| argument.parse().ok()).collect();
    let [seed, functions] = numbers[..] else {
        eprintln!("usage: random_numbers <seed> <functions>");
        std::process::exit(2);
    };
    let mut random = Random(seed as u64);
    println!("// Written by crates/rtc-tests/examples/random_numbers.rs with the seed {seed}.\n");
    println!("function shown(values: number[]): string {{");
    println!("  return values.map((value) => (Object.is(value, -0) ? \"-0\" : String(value))).join(\" \");\n}}\n");
    for at in 0..functions {
        print!("{}", random.function(at));
    }
    println!("export function run(): string {{\n  const xs = [3, -7, 0.25, 4294967296, 12];\n  return [");
    for at in 0..functions {
        println!("    f{at}(xs),");
    }
    println!("  ].join(\"\\n\");\n}}");
}
