//! What the JavaScript of a program does in an engine, with the names of the program and with the short ones.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::support::{client, text};

/// Calls the `f` of each module that it is given, and prints what it returns or throws.
const RUNNER: &str = "for (const name of process.argv.slice(2)) {\n\
    \x20 try {\n    const { f } = await import(`./${name}.mjs`);\n    console.log(name, f());\n\
    \x20 } catch (error) {\n    console.log(name, String(error));\n  }\n}\n";

/// The programs where a scope reads a variable from outside, or has a parameter, while it declares its own: the name of each
/// one, its code and what `f` returns.
const SCOPES: [(&str, &str, &str); 13] = [
    (
        "for-of",
        "export function f(): string {\n  const all = [\"a\", \"b\"];\n  let out = \"\";\n\
         \x20 for (const one of all) { out += one; }\n  return out;\n}\n",
        "ab",
    ),
    (
        "for-of-pattern",
        "export function f(): string {\n  const all: [string, string][] = [[\"a\", \"b\"]];\n  let out = \"\";\n\
         \x20 for (const [key, value] of all) { out += key + value; }\n  return out;\n}\n",
        "ab",
    ),
    (
        "for-of-inside",
        "export function f(): string {\n  const rows = [[\"a\"], [\"b\"]];\n  let out = \"\";\n\
         \x20 for (const row of rows) { for (const cell of row) { out += cell; } }\n  return out;\n}\n",
        "ab",
    ),
    (
        "for",
        "export function f(): string {\n  const first = \"a\";\n  let out = \"\";\n\
         \x20 for (let text = first; text.length < 3; text += \"b\") { out += text; }\n  return out;\n}\n",
        "aab",
    ),
    (
        "catch",
        "export function f(): string {\n  const outside = \"a\";\n  try { throw new Error(\"no\"); }\n\
         \x20 catch (unused) { const own = outside; return own; }\n}\n",
        "a",
    ),
    (
        "catch-alone",
        "export function f(): string {\n  try { throw new Error(\"no\"); }\n\
         \x20 catch (unused) { const own = \"a\"; return own; }\n}\n",
        "a",
    ),
    (
        "parameter",
        "function own(unused: string): string { const text = \"a\"; return text; }\n\
         export function f(): string { return own(\"b\"); }\n",
        "a",
    ),
    (
        "default",
        "export function f(): string {\n  const outside = \"a\";\n\
         \x20 const join = (left: string = outside, right: string = left): string => {\n\
         \x20   const own = \"b\";\n    return right + own;\n  };\n  return join();\n}\n",
        "ab",
    ),
    (
        "default-unused",
        "export function f(): string {\n  const outside = \"a\";\n\
         \x20 const alone = (unused: string = outside): string => { const own = \"b\"; return own; };\n\
         \x20 return alone();\n}\n",
        "b",
    ),
    (
        "pattern-default",
        "export function f(): string {\n  const outside = \"a\";\n  const given: { text?: string } = {};\n\
         \x20 const read = (): string => { const { text = outside } = given; return text; };\n  return read();\n}\n",
        "a",
    ),
    (
        "class",
        "class Base { text: string = \"a\"; }\n\
         export function f(): string {\n\
         \x20 class Own extends Base { more: string = \"b\"; }\n  const own = new Own();\n  return own.text + own.more;\n}\n",
        "ab",
    ),
    (
        "class-field",
        "export function f(): string {\n  const outside = \"a\";\n  class Own { text: string = outside; }\n\
         \x20 return new Own().text;\n}\n",
        "a",
    ),
    (
        "constructor",
        "class Own {\n  readonly text: string;\n\
         \x20 constructor(unused: string) { const own = \"a\"; this.text = own; }\n}\n\
         export function f(): string { return new Own(\"b\").text; }\n",
        "a",
    ),
];

/// The engine of `RT_NODE`, or the pinned one, which is for Linux: another machine has its own.
pub fn node() -> PathBuf {
    match std::env::var_os("RT_NODE") {
        Some(node) => PathBuf::from(node),
        None if cfg!(target_os = "linux") => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            xtask::strict_suite::pinned_node(&root).expect("the pinned Node.js")
        }
        None => PathBuf::from("node"),
    }
}

#[test]
fn each_scope_reads_the_variables_around_it() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("client-runs");
    fs::create_dir_all(&folder).expect("a folder");
    let runner = folder.join("run.mjs");
    fs::write(&runner, RUNNER).expect("the runner");
    let (mut names, mut expected) = (Vec::new(), Vec::new());
    for (name, code, result) in SCOPES {
        for (build, is_release) in [("development", false), ("release", true)] {
            let made = client(&[("main.ts", code)], &["f"], is_release);
            assert_eq!(made.problems, [], "{name}");
            let name = format!("{name}-{build}");
            fs::write(folder.join(format!("{name}.mjs")), text(&made, "main.js")).expect("a module");
            expected.push(format!("{name} {result}"));
            names.push(name);
        }
    }
    let ran = Command::new(node()).arg(&runner).args(&names).output().expect("Node.js runs");
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    let printed = String::from_utf8(ran.stdout).expect("a text");
    assert_eq!(printed.lines().collect::<Vec<_>>(), expected);
}
