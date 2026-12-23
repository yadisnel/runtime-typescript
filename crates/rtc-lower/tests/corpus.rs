//! The lowering rules (009 T005, SC-001): each program of `crates/rtc-tests/lower` gives the IR of its `.ir` file, which
//! the verifier accepts and which round-trips, and running it gives the text of its `.out` file, the one Node gives.
//! `RT_LOWER_BLESS=1` rewrites the `.ir` files.

mod support;

use std::path::{Path, PathBuf};

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::verify::{verify, verify_scheduled};
use rtc_lower::{Lowered, Options, async_sm, inline, js_lowering, lower, preempt, stack_check};
use rtc_types::{File, check};
use support::Machine;

/// The programs of the corpus, in name order.
fn programs() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/lower");
    let entries = std::fs::read_dir(&dir).expect("the corpus").map(|e| e.expect("an entry").path());
    let mut out: Vec<PathBuf> = entries.filter(|p| p.extension().is_some_and(|e| e == "ts")).collect();
    out.sort();
    out
}

/// The files of a program: one per `// @filename: <name>` line, or the whole text as `main.ts`.
fn files(text: &str) -> Vec<(String, String)> {
    let mut parts = text.split("// @filename: ");
    let first = parts.next().unwrap_or_default();
    let rest: Vec<(String, String)> =
        parts.filter_map(|p| p.split_once('\n')).map(|(n, t)| (n.trim().to_owned(), t.to_owned())).collect();
    if rest.is_empty() { vec![("main.ts".to_owned(), first.to_owned())] } else { rest }
}

fn lowered(text: &str, options: Options) -> Lowered {
    lowered_with(text, options, true)
}

/// The same with the variables that 008 holds as integers held as `number`, without `integers`.
fn lowered_with(text: &str, options: Options, integers: bool) -> Lowered {
    let parts = files(text);
    let inputs: Vec<File<'_>> = parts.iter().map(|(name, text)| File { name, text }).collect();
    let checked = check(&inputs).link();
    let errors: Vec<_> = checked.diagnostics.iter().map(|d| (d.code, &d.message)).collect();
    assert!(errors.is_empty(), "{errors:?}");
    let main = parts.iter().position(|(name, _)| name == "main.ts").expect("a main.ts");
    let handlers = vec![(main, "run".to_owned())];
    let mut analysis = analyze(&checked.program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    if !integers {
        analysis.integers.clear();
    }
    lower(analysis, &inputs, options)
}

/// Whether the program gives `expected` with no variable held as an integer.
fn without_integers(text: &str, expected: &Result<String, (String, String)>) -> Result<(), String> {
    let mut program = lowered_with(text, Options::default(), false).program;
    async_sm::split(&mut program);
    let ran = Machine::new(&program).run("main.ts#run");
    if ran == *expected { Ok(()) } else { Err(format!("gives {ran:?}")) }
}

/// Whether the program is right and gives `expected` with its calls inlined.
fn inlined(lowered: &Lowered, expected: &Result<String, (String, String)>) -> Result<(), String> {
    let mut program = lowered.program.clone();
    let verified = |program: &rtc_ir::Program| {
        program.modules.iter().try_for_each(|module| verify(module).map_err(|errors| format!("{errors:?}")))
    };
    inline::run(&mut program, &lowered.inlined);
    verified(&program)?;
    async_sm::split(&mut program);
    verified(&program)?;
    let ran = Machine::new(&program).run("main.ts#run");
    if ran == *expected { Ok(()) } else { Err(format!("gives {ran:?}")) }
}

#[test]
fn programs_lower_to_their_ir_and_run() {
    let bless = std::env::var_os("RT_LOWER_BLESS").is_some();
    let mut wrong = Vec::new();
    for path in programs() {
        let name = path.file_stem().expect("a name").to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).expect("a program");
        let lowered = lowered(&text, Options::default());
        assert_eq!(lowered.unsupported, [], "{name}");
        let mut ir = String::new();
        for module in &lowered.program.modules {
            let printed = print(module);
            assert_eq!(parse(&printed).as_ref(), Ok(module), "{name}\n{printed}");
            assert_eq!(verify(module), Ok(()), "{name}\n{printed}");
            ir.push_str(&printed);
        }
        let file = path.with_extension("ir");
        if bless {
            std::fs::write(&file, &ir).expect("the IR is written");
        }
        if std::fs::read_to_string(&file).unwrap_or_default() != ir {
            wrong.push(format!("{name}: another IR\n{ir}"));
        }
        let mut split = lowered.program.clone();
        async_sm::split(&mut split);
        for module in &split.modules {
            assert_eq!(verify(module), Ok(()), "{name}\n{}", print(module));
        }
        let ran = Machine::new(&split).run("main.ts#run");
        wrong.extend(inlined(&lowered, &ran).err().map(|error| format!("{name}, with its calls inlined: {error}")));
        wrong.extend(without_integers(&text, &ran).err().map(|error| format!("{name}, without integers: {error}")));
        let mut marked = split.clone();
        js_lowering::mark(&mut marked);
        assert_eq!(Machine::new(&marked).run("main.ts#run"), ran, "{name}, marked for JavaScript");
        let mut scheduled = split.clone();
        preempt::add(&mut scheduled);
        stack_check::add(&mut scheduled);
        assert!(scheduled.modules.iter().all(|m| verify_scheduled(m).is_ok()), "{name}");
        assert_eq!(Machine::new(&scheduled).run("main.ts#run"), ran, "{name}");
        let expected = match text.lines().next().and_then(|l| l.strip_prefix("// @throws: ")) {
            // The runtime function that throws and what it is given, or the name of a binding read too early.
            Some(thrown) => {
                let (function, given) = thrown.split_once(": ").unwrap_or(("rt_tdz_fail", thrown));
                Err((function.to_owned(), given.to_owned()))
            }
            None => Ok(std::fs::read_to_string(path.with_extension("out")).expect("an .out file")),
        };
        if ran != expected {
            wrong.push(format!("{name}: gives {ran:?}, expected {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}
