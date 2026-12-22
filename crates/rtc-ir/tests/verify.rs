//! The verifier on its corpus (009 T004, FR-003, SC-004): each `.ir` file of `verify_corpus/rejected` gives exactly the
//! errors of its `.expected` file, and each one of `verify_corpus/accepted` gives none.

use std::path::{Path, PathBuf};

use rtc_ir::Type;
use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::verify::verify;

/// The `.ir` files of a folder of the corpus, in name order.
fn files(folder: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/verify_corpus").join(folder);
    let entries = std::fs::read_dir(&dir).expect("the corpus").map(|e| e.expect("an entry").path());
    let mut out: Vec<PathBuf> = entries.filter(|p| p.extension().is_some_and(|e| e == "ir")).collect();
    out.sort();
    assert!(!out.is_empty(), "{folder} is empty");
    out
}

/// The errors of a file, one per line.
fn errors(path: &Path) -> String {
    let text = std::fs::read_to_string(path).expect("a file of the corpus");
    let module = parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(parse(&print(&module)).as_ref(), Ok(&module), "{}", path.display());
    let errors = verify(&module).err().unwrap_or_default();
    errors.iter().flat_map(|e| [e.to_string(), "\n".to_owned()]).collect()
}

#[test]
fn malformed_modules_are_rejected_with_their_errors() {
    let mut wrong = Vec::new();
    for path in files("rejected") {
        let expected = std::fs::read_to_string(path.with_extension("expected")).unwrap_or_default();
        let found = errors(&path);
        if found != expected || found.is_empty() {
            wrong.push(format!("{}\n--- expected\n{expected}--- found\n{found}", path.display()));
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn right_modules_are_accepted() {
    for path in files("accepted") {
        assert_eq!(errors(&path), "", "{}", path.display());
    }
}

/// What the text format cannot write: a span in a file the module does not have.
#[test]
fn a_span_needs_its_file() {
    let text = "module m\nfile m.ts\nfn @f() -> void span(m.ts:1:1) {\nblock0:\n    return\n}";
    let mut module = parse(text).expect("a module");
    module.functions[0].blocks[0].insts[0].span.file = 1;
    let errors = verify(&module).expect_err("an error");
    assert_eq!(errors[0].to_string(), "@f block0: `return` has a span without a file");
}

/// The types of the declarations are checked in functions with no use for them too.
#[test]
fn a_module_without_functions_is_checked() {
    let mut module = parse("module m\nglobal 0 @x: f64").expect("a module");
    assert_eq!(verify(&module), Ok(()));
    module.globals[0].ty = Type::array(Type::Struct(0));
    assert_eq!(verify(&module).expect_err("an error").len(), 1);
}
