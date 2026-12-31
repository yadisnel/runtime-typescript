//! What the code of an island gets of a module that it loads with `import()`, and the files of the browser.

use std::fs;
use std::path::Path;
use std::process::Command;

use rtc_client::Client;
use xtask::strict_suite::node_of_tests;

use crate::support::{client, client_served, text};

/// Calls the `f` of the module twice, which gives a promise. The runtime looks for the islands of the page when it runs, and
/// that of a development build waits for their new code.
const RUNNER: &str = "const addEventListener = () => {};\n\
    globalThis.document = { readyState: \"complete\", querySelectorAll: () => [], addEventListener };\n\
    const { f } = await import(\"./main.js\");\nconsole.log(await f());\nconsole.log(await f());\n";

/// What the browser prints for the `f` of the first one of `files`, in each build.
fn printed(name: &str, files: &[(&str, &str)]) -> Vec<String> {
    let run = |(build, is_release)| {
        let made = client(files, &["f"], is_release);
        assert_eq!(made.problems, []);
        ran(&format!("{name}-{build}"), &made)
    };
    [("development", false), ("release", true)].map(run).to_vec()
}

fn ran(name: &str, made: &Client) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("client-loads-{name}"));
    fs::create_dir_all(&folder).expect("a folder");
    fs::write(folder.join("package.json"), "{\"type\":\"module\"}").expect("the package");
    for module in &made.modules {
        fs::write(folder.join(&module.name), &module.text).expect("a module");
    }
    let main = made.modules.iter().find(|module| module.name.starts_with("main")).expect("the first module");
    fs::write(folder.join("runner.js"), RUNNER.replace("main.js", &main.name)).expect("the runner");
    let node = node_of_tests(&root).expect("Node.js");
    let ran = Command::new(node).arg(folder.join("runner.js")).output().expect("Node.js runs");
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8(ran.stdout).expect("a text").split_whitespace().collect::<Vec<_>>().join(" ")
}

const PART: (&str, &str) = (
    "part.ts",
    "import { shared } from \"./shared.ts\";\nconsole.log(\"part\");\nexport let count = 0;\n\
     export function add(by: i32): i32 { count += 1; return by + 1; }\n\
     export class Box { #held: string; constructor(held: string) { this.#held = held; } show(): string { return this.#held; } }\n\
     export default shared;\n",
);
const SHARED: (&str, &str) = ("shared.ts", "console.log(\"shared\");\nexport const shared = \"both\";\n");

#[test]
fn a_module_runs_the_first_time_that_something_loads_it() {
    let main = "import { shared } from \"./shared.ts\";\nconsole.log(\"main\");\n\
         export async function f(): Promise<string> {\n\
         \x20 console.log(\"f\", shared);\n  const part = await import(\"./part.ts\");\n\
         \x20 const { Box } = await import(\"./part.ts\");\n\
         \x20 return `${part.add(1)} ${part.count} ${new Box(\"box\").show()} ${part.default}`;\n}\n";
    let files = [("main.ts", main), PART, SHARED];
    let expected = "shared main f both part 2 1 box both f both 2 2 box both";
    assert_eq!(printed("first", &files), [expected; 2]);
    let made = client(&files, &["f"], true);
    assert!(!text(&made, "main.js").contains("console.log(\"part\")"));
    let main = made.modules.iter().find(|module| module.name == "main.js").expect("the module");
    assert!(!main.imports.contains(&"part.js".to_owned()), "a page asks at once only for what runs at once");
}

/// The names of the loaded module are its own, whoever declares them.
#[test]
fn a_loaded_module_gives_what_it_exports_of_others() {
    let main = "export async function f(): Promise<string> {\n\
         \x20 const all = await import(\"./all.ts\");\n  return `${all.shared} ${all.again} ${all.inner.shared}`;\n}\n";
    let all = "export * from \"./shared.ts\";\nexport { shared as again } from \"./shared.ts\";\n\
         export * as inner from \"./shared.ts\";\n";
    let files = [("main.ts", main), ("all.ts", all), SHARED];
    assert_eq!(printed("others", &files), ["shared both both both both both both"; 2]);
}

/// A module that is also imported runs with the others, and the call gives the same one.
#[test]
fn a_module_that_is_loaded_and_imported_is_one() {
    let main = "import { add } from \"./part.ts\";\nexport async function f(): Promise<string> {\n\
         \x20 add(1);\n  return String((await import(\"./part.ts\")).count);\n}\n";
    assert_eq!(printed("one", &[("main.ts", main), PART, SHARED]), ["shared part 1 2"; 2]);
}

const ROUND: (&str, &str) = (
    "main.ts",
    "export const own = \"own\";\nexport async function f(): Promise<string> {\n\
     \x20 return (await import(\"./back.ts\")).back() + (await import(\"./main.ts\")).own;\n}\n",
);
const BACK: (&str, &str) = (
    "back.ts",
    "import { own } from \"./main.ts\";\nexport function back(): string { return `back ${own} `; }\n\
     export async function again(): Promise<string> { return (await import(\"./main.ts\")).f(); }\n",
);

/// The name of each file says what all the files of the circle have.
#[test]
fn modules_that_load_each_other_have_names_that_say_their_texts() {
    assert_eq!(printed("round", &[ROUND, BACK]), ["back own own back own own"; 2]);
    let served = |name: &str, bytes: &[u8]| {
        let sum = bytes.iter().fold(7_u64, |sum, byte| sum.wrapping_mul(1_099_511_628_211) ^ u64::from(*byte));
        format!("{name}.{sum:016x}.js")
    };
    let made = |back: &str| client_served(&[ROUND, ("back.ts", back)], &["f"], true, &served);
    let (first, same) = (made(BACK.1), made(BACK.1));
    assert_eq!(first.modules, same.modules);
    assert_eq!(ran("round-served", &first), "back own own back own own");
    let other = made(&BACK.1.replace("`back", "`other"));
    for (one, changed) in first.modules.iter().zip(&other.modules).filter(|(one, _)| !one.name.starts_with("rt.")) {
        assert_ne!(one.name, changed.name);
    }
}

/// A name that the program gives does not hide the object of the module.
#[test]
fn a_loaded_module_may_export_any_name() {
    let main = "export async function f(): Promise<string> {\n\
         \x20 const loaded = \"a\";\n  const all = await import(\"./named.ts\");\n\
         \x20 return loaded + all.module + all.loaded + all.space;\n}\n";
    let named = "export const module = \"b\";\nexport const loaded = \"c\";\nexport const space = \"d\";\n";
    assert_eq!(printed("named", &[("main.ts", main), ("named.ts", named)]), ["abcd abcd"; 2]);
}

/// Each loaded module runs what it imports in the order of its text, whatever the order in the others.
#[test]
fn what_a_loaded_module_imports_runs_in_its_order() {
    let main = "export async function f(): Promise<string> {\n\
         \x20 const { right } = await import(\"./right.ts\");\n  const { left } = await import(\"./left.ts\");\n\
         \x20 return `${right} ${left}`;\n}\n\
         export async function other(): Promise<string> {\n  return (await import(\"./last.ts\")).last;\n}\n";
    let files = [
        ("main.ts", main),
        (
            "right.ts",
            "import { first } from \"./first.ts\";\nimport { last } from \"./last.ts\";\nexport const right = first + last;\n",
        ),
        ("left.ts", "import { last } from \"./last.ts\";\nexport const left = last;\n"),
        ("last.ts", "console.log(\"last\");\nexport const last = \"z\";\n"),
        ("first.ts", "console.log(\"first\");\nexport const first = \"a\";\n"),
    ];
    assert_eq!(printed("siblings", &files), ["first last az z az z"; 2]);
}
