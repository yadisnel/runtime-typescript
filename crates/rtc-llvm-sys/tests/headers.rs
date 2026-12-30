//! Every declaration of the crate is the one of the headers of the pinned LLVM (052 FR-008), which are in `headers/`.

use std::fs;
use std::path::{Path, PathBuf};

use rtc_llvm_sys::{DECLARATIONS, Llvm, VERSION};

/// The names of the targets, which `Target.h` writes once for all of them.
const TARGETS: [&str; 2] = ["X86", "AArch64"];
/// The types that are the same in both languages.
const PLAIN: [(&str, &str); 5] =
    [("c_char", "char"), ("c_int", "int"), ("c_uint", "unsigned"), ("c_void", "void"), ("usize", "size_t")];

fn headers(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("the headers") {
        let path = entry.expect("a file").path();
        if path.is_dir() { headers(&path, out) } else { out.push(path) }
    }
}

/// The headers without their comments.
fn code() -> String {
    let mut files = Vec::new();
    headers(&Path::new(env!("CARGO_MANIFEST_DIR")).join("headers"), &mut files);
    let mut out = String::new();
    for file in files.iter().filter(|file| file.extension().is_some_and(|extension| extension == "h")) {
        let text = fs::read_to_string(file).expect("a header");
        let mut rest = &*text;
        while let Some((before, comment)) = rest.split_once("/*") {
            out.push_str(before);
            rest = comment.split_once("*/").expect("the end of the comment").1;
        }
        out.push_str(rest);
    }
    out
}

/// A type of this crate as C writes it.
fn in_c(ty: &str) -> String {
    let words: Vec<&str> = ty.split_whitespace().collect();
    let (pointers, name) = words.split_at(words.len() - 1);
    let plain = PLAIN.iter().find(|(rust, _)| *rust == name[0]).map(|(_, c)| (*c).to_owned());
    let mut out = plain.unwrap_or_else(|| format!("LLVM{}", name[0]));
    for pointer in pointers.concat().split('*').rev().filter(|pointer| !pointer.is_empty()) {
        out = if pointer == "const" { format!("{out} const*") } else { format!("{out}*") };
    }
    out
}

/// A parameter or a result of a header without its name, with `const` after what it is said of.
fn normal(ty: &str, has_name: bool) -> String {
    let spaced = ty.replace('*', " * ").replace("LLVM_C_ABI", " ");
    let mut words: Vec<&str> = spaced.split_whitespace().collect();
    let count = words.iter().filter(|word| !matches!(**word, "const" | "*")).count();
    if has_name && count > 1 {
        words.pop();
    }
    if words[0] == "const" {
        words.swap(0, 1);
    }
    words.join(" ").replace(" *", "*")
}

/// The result and the parameters that the headers give to `name`.
fn declared(code: &str, name: &str) -> (String, Vec<String>) {
    let found = code
        .match_indices(&format!("{name}("))
        .find(|(at, _)| code[..*at].chars().next_back().is_some_and(|before| before.is_whitespace() || before == '*'));
    let (at, _) = found.unwrap_or_else(|| panic!("the headers have no {name}"));
    let start = code[..at].rfind([';', '}', '{']).map_or(0, |end| end + 1);
    // A line of the preprocessor before it is no part of the result.
    let result = code[start..at].rsplit("\n\n").next().expect("the result");
    let parameters = &code[at + name.len() + 1..];
    let parameters = parameters.split_once(')').expect("the end of the parameters").0;
    let parameters = parameters.split(',').map(|one| normal(one, true)).filter(|one| one != "void").collect();
    (normal(result, false), parameters)
}

#[test]
fn every_declaration_is_that_of_the_headers() {
    let code = code();
    for declaration in DECLARATIONS {
        if declaration.name.starts_with("LLVMInitialize") {
            // `#define LLVM_TARGET(TargetName) void LLVMInitialize##TargetName##TargetInfo(void);`
            let target = TARGETS.iter().find(|target| declaration.name.contains(*target)).expect("a target of rt");
            let general = declaration.name.replacen(target, "##TargetName##", 1);
            assert!(code.contains(&format!("void {general}(void);")), "{general}");
            assert_eq!((declaration.parameters.len(), declaration.result), (0, ""), "{general}");
            continue;
        }
        let result = if declaration.result.is_empty() { "void".to_owned() } else { in_c(declaration.result) };
        let parameters: Vec<String> = declaration.parameters.iter().map(|ty| in_c(ty)).collect();
        assert_eq!((result, parameters), declared(&code, declaration.name), "{}", declaration.name);
    }
}

#[test]
fn llvm_is_the_pinned_one() {
    let llvm = Llvm::load().expect("LLVM");
    assert_eq!(llvm.version(), VERSION);
    let pinned = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fetch-pinned.sh"));
    let entry = format!("\"llvm-project|{}.{}.{}|", VERSION.0, VERSION.1, VERSION.2);
    assert!(pinned.expect("the pinned files").contains(&entry), "{entry}");
}
