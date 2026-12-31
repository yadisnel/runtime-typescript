//! The native integers in a running program: each program of
//! `crates/rtc-tests/overflow` and of `crates/rtc-tests/lower/js` gives its `.out` in every build. One that starts with `// @throws: <code>` throws that
//! code in a development build, and gives its `.release.out` in a release one.

#[path = "support/native.rs"]
mod native;
mod support;

use std::path::{Path, PathBuf};

use native::lowered;
use rtc_ir::verify::verify;
use rtc_lower::Options;
use support::Machine;

/// What the program gives, or the code it throws.
fn given(text: &str, release: bool) -> Result<String, String> {
    let lowered = lowered(text, Options { release, ..Options::default() });
    assert_eq!(lowered.unsupported, []);
    for module in &lowered.program.modules {
        assert_eq!(verify(module), Ok(()), "{}", rtc_ir::printer::print(module));
    }
    Machine::new(&lowered.program).run("main.ts#run").map_err(|(code, _)| code)
}

fn programs() -> Vec<PathBuf> {
    let folders = ["../rtc-tests/overflow", "../rtc-tests/lower/js"];
    let folders = folders.into_iter().map(|folder| Path::new(env!("CARGO_MANIFEST_DIR")).join(folder));
    let entries = folders.flat_map(|folder| std::fs::read_dir(folder).expect("the programs"));
    let entries = entries.map(|entry| entry.expect("an entry").path());
    let mut out: Vec<PathBuf> = entries.filter(|p| p.extension().is_some_and(|e| e == "ts")).collect();
    out.sort();
    out
}

#[test]
fn each_program_gives_its_output_in_every_build() {
    let read = |path: PathBuf| std::fs::read_to_string(path).expect("the output");
    let mut wrong = Vec::new();
    for path in programs() {
        let text = std::fs::read_to_string(&path).expect("a program");
        let thrown = text.lines().next().and_then(|line| line.strip_prefix("// @throws: "));
        let (development, release) = match thrown {
            Some(code) => (Err(code.to_owned()), Ok(read(path.with_extension("release.out")))),
            None => (Ok(read(path.with_extension("out"))), Ok(read(path.with_extension("out")))),
        };
        for (release, expected) in [(false, development), (true, release)] {
            let found = given(&text, release);
            if found != expected {
                wrong.push(format!("{} release={release}\n{found:?}\n{expected:?}", path.display()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_remainder_by_zero_throws_in_every_build() {
    let text = "function rest(a: i32, b: i32): i32 {\n  return a % b;\n}\n\
        export function run(): string {\n  return `${rest(1, 0)}`;\n}\n";
    for release in [false, true] {
        assert_eq!(given(text, release), Err("ERR_DIV_ZERO".to_owned()));
    }
}

#[test]
fn an_integer_of_64_bits_keeps_its_digits_as_an_unknown_value() {
    let text = "function show(value: unknown): string {\n  return `${typeof value} ${String(value)}`;\n}\n\
        export function run(): string {\n  const long: i64 = 9007199254740993;\n\
        const past: u64 = 18446744073709551615;\n  const short: i64 = 1;\n\
        return [show(long), show(past), show(short)].join(\" \");\n}\n";
    let expected = "number 9007199254740993 number 18446744073709551615 number 1";
    assert_eq!(given(text, false), Ok(expected.to_owned()));
}
