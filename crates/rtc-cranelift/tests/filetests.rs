//! Runs the `.clif` files of `cranelift/filetests` that Cranelift checks against an exact output: the machine
//! instructions of `test compile precise-output`, the function left by `test optimize precise-output` and the errors of
//! `test verifier`. The disassembly that follows the machine instructions in the first ones needs Capstone and is not
//! compared; `rtc-cranelift-gen` and the unit tests of each target cover the encoding.

mod reader;

use std::path::{Path, PathBuf};

use reader::{Details, IsaSpec, ParseOptions, TestCommand, TestFile, TestOption, parse_test};
use rtc_cranelift::Context;
use rtc_cranelift::control::ControlPlane;
use rtc_cranelift::ir::Function;
use rtc_cranelift::isa::TargetIsa;
use rtc_cranelift::settings::{Flags, FlagsOrIsa};
use rtc_cranelift::verify_function;

/// The line of an expected output where the disassembly starts.
const DISASSEMBLY: &str = "Disassembled:";

/// The `.clif` files under a folder, in name order.
fn files(folder: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/filetests")
            .join(folder),
    ];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("a folder of tests") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The lines a function must give: the comments after it, up to the disassembly.
fn expected(details: &Details) -> Vec<String> {
    let comments = details
        .comments
        .iter()
        .map(|comment| comment.text)
        .filter(|text| !text.starts_with(";;"));
    let lines = comments.map(|text| {
        text.strip_prefix("; ")
            .or_else(|| text.strip_prefix(';'))
            .unwrap_or(text)
    });
    let mut lines: Vec<String> = lines
        .take_while(|line| *line != DISASSEMBLY)
        .map(str::to_owned)
        .collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

fn same(actual: &[&str], details: &Details) -> Result<(), String> {
    let expected = expected(details);
    if actual == expected {
        return Ok(());
    }
    Err(format!(
        "expected:\n{}\nactual:\n{}",
        expected.join("\n"),
        actual.join("\n")
    ))
}

fn compile(
    function: &Function,
    details: &Details,
    isa: &dyn TargetIsa,
    fails: bool,
) -> Result<(), String> {
    let mut context = Context::for_function(function.clone());
    context.set_disasm(true);
    match context.compile(isa, &mut ControlPlane::default()) {
        Ok(_) if fails => Err("compiled, but an error was expected".to_owned()),
        Err(_) if fails => Ok(()),
        Err(error) => Err(format!("{:?}", error.inner)),
        Ok(compiled) => {
            let text = compiled.vcode.as_ref().expect("the machine instructions");
            let lines: Vec<&str> = std::iter::once("VCode:").chain(text.lines()).collect();
            same(&lines, details)
        }
    }
}

fn optimize(function: &Function, details: &Details, isa: &dyn TargetIsa) -> Result<(), String> {
    let mut context = Context::for_function(function.clone());
    context
        .optimize(isa, &mut ControlPlane::default())
        .map_err(|error| error.to_string())?;
    let text = format!("{:?}", context.func);
    same(&text.lines().collect::<Vec<_>>(), details)
}

/// Every `error:` annotation has its error at the same place, and every error has its annotation.
fn verify(function: &Function, details: &Details, flags: FlagsOrIsa) -> Result<(), String> {
    let annotations = details.comments.iter().filter_map(|comment| {
        let text = comment
            .text
            .trim_start_matches(';')
            .trim_start()
            .strip_prefix("error:")?;
        Some((comment.entity, text.trim()))
    });
    let mut errors = verify_function(function, flags)
        .err()
        .map_or_else(Vec::new, |errors| errors.0);
    for (place, message) in annotations {
        let found = errors
            .iter()
            .position(|error| error.location == place && error.message.contains(message));
        errors.swap_remove(found.ok_or_else(|| format!("no error at {place}: {message}"))?);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!("unexpected errors: {errors:?}"))
    }
}

fn run_command(
    command: &TestCommand,
    test: &TestFile,
    flags: &Flags,
    isa: Option<&dyn TargetIsa>,
) -> Vec<String> {
    let fisa = FlagsOrIsa { flags, isa };
    let run = |function: &Function, details: &Details| {
        let isa = || isa.ok_or("the test needs a target");
        match (command.command, &command.options[..]) {
            ("verifier", []) => verify(function, details, fisa),
            ("compile", [TestOption::Flag("expect-fail")]) => {
                compile(function, details, isa()?, true)
            }
            ("compile", [TestOption::Flag("precise-output")]) => {
                compile(function, details, isa()?, false)
            }
            ("optimize", [TestOption::Flag("precise-output")]) => {
                optimize(function, details, isa()?)
            }
            _ => Err(format!("unknown test: {command}")),
        }
    };
    let failure = |(function, details): &(Function, Details)| {
        let error = run(function, details).err()?;
        Some(format!("line {}: {error}", details.location.line_number))
    };
    test.functions.iter().filter_map(failure).collect()
}

/// Runs every test of a file for every target it names and gives the failures.
fn run_file(path: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).expect("a test");
    let options = ParseOptions {
        machine_code_cfg_info: true,
        ..ParseOptions::default()
    };
    let test = match parse_test(&text, options) {
        Ok(test) => test,
        Err(error) => return vec![error.to_string()],
    };
    let run = |command| match &test.isa_spec {
        IsaSpec::None(flags) => run_command(command, &test, flags, None),
        IsaSpec::Some(isas) => isas
            .iter()
            .flat_map(|isa| run_command(command, &test, isa.flags(), Some(&**isa)))
            .collect(),
    };
    test.commands.iter().flat_map(run).collect()
}

fn run_folder(folder: &str) {
    let files = files(folder);
    assert!(!files.is_empty(), "no test in {folder}");
    let mut failures = Vec::new();
    for path in &files {
        failures.extend(
            run_file(path)
                .into_iter()
                .map(|failure| format!("{}: {failure}", path.display())),
        );
    }
    assert!(
        failures.is_empty(),
        "{} failures\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
fn x86_64_machine_instructions() {
    run_folder("isa/x64");
}

#[test]
fn aarch64_machine_instructions() {
    run_folder("isa/aarch64");
}

#[test]
fn alias_analysis() {
    run_folder("alias");
}

#[test]
fn optimizations() {
    run_folder("egraph");
}

#[test]
fn verifier_errors() {
    run_folder("verifier");
}
