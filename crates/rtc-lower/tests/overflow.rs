//! The native integers in a running program (004 T005, FR-004 to FR-007, FR-009): each program of
//! `crates/rtc-tests/overflow` gives its `.out` in every build. One that starts with `// @throws: <code>` throws that
//! code in a development build, and gives its `.release.out` in a release one.

mod support;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::verify::verify;
use rtc_lower::{Lowered, Options, lower};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};
use support::Machine;

const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");

fn lowered(text: &str, options: Options) -> Lowered {
    let module = parse_file(text.as_bytes(), FileKind::Ts).program;
    let program = Linked { file: File { name: "main.ts", text }, module, imports: HashMap::new() };
    let checked = check_linked(vec![program], ENVIRONMENT).link();
    let errors: Vec<_> = checked.diagnostics.iter().map(|d| (d.code, d.start, &d.message)).collect();
    assert!(errors.is_empty(), "{errors:?}");
    let handlers = vec![(0, "run".to_owned())];
    let analysis = analyze(&checked.program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    lower(analysis, &[File { name: "main.ts", text }], options)
}

/// What the program gives, or the code it throws.
fn given(text: &str, release: bool) -> Result<String, String> {
    let lowered = lowered(text, Options { release });
    assert_eq!(lowered.unsupported, []);
    for module in &lowered.program.modules {
        assert_eq!(verify(module), Ok(()), "{}", rtc_ir::printer::print(module));
    }
    Machine::new(&lowered.program).run("main.ts#run").map_err(|(code, _)| code)
}

fn programs() -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/overflow");
    let entries = std::fs::read_dir(folder).expect("the programs").map(|e| e.expect("an entry").path());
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
fn an_integer_of_64_bits_does_not_become_an_unknown_value() {
    let text = "function show(value: unknown): string {\n  return typeof value;\n}\n\
        export function run(): string {\n  const long: i64 = 1;\n  return show(long);\n}\n";
    let what: Vec<String> = lowered(text, Options::default()).unsupported.into_iter().map(|u| u.what).collect();
    assert_eq!(what, ["a value of type `i64` where its type is not known"]);
}
