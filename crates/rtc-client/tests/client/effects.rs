//! What the modules that an island imports without names do in the browser, and when.

use std::fs;
use std::path::Path;
use std::process::Command;

use xtask::strict_suite::node_of_tests;

use crate::support::{client, text};

/// What the modules of `files` print when the browser loads the first one, in each build.
fn printed(name: &str, files: &[(&str, &str)]) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let run = |(build, is_release)| {
        let made = client(files, &["f"], is_release);
        assert_eq!(made.problems, []);
        assert!(made.modules.iter().all(|module| !module.text.trim().is_empty()), "{:?}", made.modules);
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("client-effects-{name}-{build}"));
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("package.json"), "{\"type\":\"module\"}").expect("the package");
        for module in &made.modules {
            fs::write(folder.join(&module.name), &module.text).expect("a module");
        }
        let node = node_of_tests(&root).expect("Node.js");
        let ran = Command::new(node).arg(folder.join("main.js")).output().expect("Node.js runs");
        assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
        String::from_utf8(ran.stdout).expect("a text").split_whitespace().collect::<Vec<_>>().join(" ")
    };
    [("development", false), ("release", true)].map(run).to_vec()
}

#[test]
fn a_module_without_names_runs_in_its_place() {
    let files = [
        (
            "main.ts",
            "import \"./first.ts\";\nimport { two } from \"./second.ts\";\nimport \"./third.ts\";\n\
             import \"./first.ts\";\nconsole.log(\"main\");\nexport function f(): number { return two; }\n",
        ),
        ("first.ts", "import \"./inner.ts\";\nconsole.log(\"first\");\n"),
        ("inner.ts", "console.log(\"inner\");\n"),
        ("second.ts", "import \"./inner.ts\";\nconsole.log(\"second\");\nexport const two = 2;\n"),
        ("third.ts", "console.log(\"third\");\n"),
    ];
    assert_eq!(printed("order", &files), ["inner first second third main"; 2]);
}

/// A module that only declares things does nothing, and what it imports still runs.
#[test]
fn a_module_that_does_nothing_has_no_file() {
    let files = [
        ("main.ts", "import \"./pure.ts\";\nimport \"./alone.ts\";\nexport function f(): string { return \"f\"; }\n"),
        ("pure.ts", "import \"./deep.ts\";\nexport const pure = 1;\n"),
        ("alone.ts", "export const alone = 1;\n"),
        ("deep.ts", "console.log(\"deep\");\n"),
    ];
    assert_eq!(printed("pure", &files), ["deep"; 2]);
    let made = client(&files, &["f"], true);
    let mut names: Vec<&str> = made.modules.iter().map(|module| module.name.as_str()).collect();
    names.retain(|name| *name != "rt.js");
    assert_eq!(names, ["deep.js", "main.js"]);
}

/// Two modules that import each other are one file, and each one runs once.
#[test]
fn a_circle_of_modules_runs_once() {
    let files = [
        ("main.ts", "import \"./a.ts\";\nconsole.log(\"main\");\nexport function f(): string { return \"f\"; }\n"),
        ("a.ts", "import \"./b.ts\";\nconsole.log(\"a\");\n"),
        ("b.ts", "import \"./a.ts\";\nconsole.log(\"b\");\n"),
    ];
    assert_eq!(printed("circle", &files), ["b a main"; 2]);
}

#[test]
fn an_import_of_types_runs_nothing() {
    let files = [
        ("main.ts", "import type { T } from \"./types.ts\";\nexport function f(): T { return 1; }\n"),
        ("types.ts", "console.log(\"types\");\nexport type T = number;\n"),
    ];
    let made = client(&files, &["f"], true);
    assert!(made.modules.iter().all(|module| !module.text.contains("types")), "{}", text(&made, "main.js"));
}
