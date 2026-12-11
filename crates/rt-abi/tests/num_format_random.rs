//! The number formatting of 004 FR-009 on 10^7 random doubles against the reference engine (SC-003): any bit pattern,
//! so every exponent, the subnormals and NaN, with `Number::toString`, and 10^6 of them with each of `toFixed`,
//! `toExponential`, `toPrecision` and `toString(radix)` with varied arguments. The pinned Node.js runs on Linux only.

#![cfg(target_os = "linux")]

use std::path::PathBuf;

use rt_abi::num_format::{to_exponential, to_fixed, to_precision, to_radix, to_string};

const COUNT: usize = 10_000_000;
/// One in this many doubles also goes through the other operations.
const OTHERS_EVERY: usize = 10;

/// The reference engine's side: one line per double, and for one in ten the other operations on following lines.
const SCRIPT: &str = r#"
const fs = require("node:fs");
const buf = fs.readFileSync(process.argv[2]);
const xs = new Float64Array(buf.buffer, buf.byteOffset, buf.length / 8);
const out = [];
for (let i = 0; i < xs.length; i++) {
  const x = xs[i];
  out.push(x.toString());
  if (i % 10 === 0) {
    const k = (i / 10) % 21;
    out.push(x.toFixed(k));
    out.push(x.toExponential(k));
    out.push(x.toPrecision(k + 1));
    out.push(x.toString(2 + ((i / 10) % 35)));
  }
  if (out.length >= 100000) { process.stdout.write(out.join("\n") + "\n"); out.length = 0; }
}
process.stdout.write(out.join("\n") + (out.length ? "\n" : ""));
"#;

/// xorshift64*: a fixed sequence of bit patterns.
fn doubles() -> Vec<f64> {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    (0..COUNT)
        .map(|_| {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            f64::from_bits(state.wrapping_mul(0x2545_F491_4F6C_DD1D))
        })
        .collect()
}

/// Our side, in the order of the script.
fn ours(xs: &[f64]) -> Vec<String> {
    let mut out = Vec::with_capacity(xs.len() + xs.len() / OTHERS_EVERY * 4);
    for (i, &x) in xs.iter().enumerate() {
        out.push(to_string(x));
        if i % OTHERS_EVERY == 0 {
            let k = u32::try_from((i / OTHERS_EVERY) % 21).expect("small");
            let radix = 2 + u32::try_from((i / OTHERS_EVERY) % 35).expect("small");
            out.push(to_fixed(x, k).expect("in range"));
            out.push(to_exponential(x, Some(k)).expect("in range"));
            out.push(to_precision(x, Some(k + 1)).expect("in range"));
            out.push(to_radix(x, radix).expect("in range"));
        }
    }
    out
}

#[test]
fn ten_million_random_doubles_match_the_reference_engine() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let node = match std::env::var_os("RT_NODE") {
        Some(node) => PathBuf::from(node),
        None => xtask::strict_suite::pinned_node(&root).expect("the pinned Node.js"),
    };
    let xs = doubles();
    let dir = std::env::temp_dir().join(format!("rt-num-format-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let input = dir.join("doubles.bin");
    let bytes: Vec<u8> = xs.iter().flat_map(|x| x.to_le_bytes()).collect();
    std::fs::write(&input, bytes).expect("write");
    let script = dir.join("format.cjs");
    std::fs::write(&script, SCRIPT).expect("write");
    let output = std::process::Command::new(&node).arg(&script).arg(&input).output().expect("node runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let theirs = String::from_utf8(output.stdout).expect("UTF-8");
    let ours = ours(&xs);
    let mut lines = theirs.lines();
    let mut differences = Vec::new();
    for (n, mine) in ours.iter().enumerate() {
        let expected = lines.next().unwrap_or("<missing>");
        if expected != mine && differences.len() < 10 {
            differences.push(format!("line {n}: expected {expected}, got {mine}"));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
