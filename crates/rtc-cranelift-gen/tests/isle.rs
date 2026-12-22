//! The tests of `cranelift-isle`: its example files compile, fail, link and run as their directory says.

use rtc_cranelift_gen::isle::compile;
use rtc_cranelift_gen::isle::error::Errors;
use std::path::{Path, PathBuf};
use std::process::Command;

fn examples(kind: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/isle_examples")
        .join(kind);
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("the directory of examples")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "isle"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no examples in {kind}");
    files
}

fn build(file: &Path) -> Result<String, Errors> {
    compile::from_files([file], &Default::default())
}

/// Compiles the generated code with the driver next to the example and returns the executable.
fn link(file: &Path) -> PathBuf {
    let name = file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a file name");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).expect("the output directory");
    let code = build(file).unwrap_or_else(|errors| panic!("{}: {errors}", file.display()));
    std::fs::write(dir.join(format!("{name}.rs")), code).expect("the generated code");
    let main = format!("{name}_main.rs");
    std::fs::copy(file.with_file_name(&main), dir.join(&main)).expect("the driver");
    let output = dir.join("out");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let status = Command::new(rustc)
        .arg(dir.join(&main))
        .arg("-o")
        .arg(&output)
        .status()
        .expect("rustc");
    assert!(status.success(), "{} does not compile", file.display());
    output
}

#[test]
fn pass() {
    for file in examples("pass") {
        build(&file).unwrap_or_else(|errors| panic!("{}: {errors}", file.display()));
    }
}

#[test]
fn fail() {
    for file in examples("fail") {
        let errors = build(&file).expect_err("an example that must fail");
        assert!(
            !errors.to_string().is_empty(),
            "{} fails without a message",
            file.display()
        );
    }
}

#[test]
fn links() {
    for file in examples("link") {
        link(&file);
    }
}

#[test]
fn runs() {
    for file in examples("run") {
        let status = Command::new(link(&file)).status().expect("the example");
        assert!(status.success(), "{} exits with {status}", file.display());
    }
}
