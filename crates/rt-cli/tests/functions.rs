//! A project with server functions, checked and lowered with `rt:http` as it is in `std/`.

mod program;
mod support;
mod toolchain;

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use program::{install_start, undefined};
use rt_project::analysis::{Analysis, analyse};
use rt_project::pool::Threads;
use rt_project::{manifest, project};
use rtc_resolve::provider::MemoryProvider;
use support::{Project, Ran};

const SERVER: &str = "import { action, query, type Ctx } from \"rt:http\";
interface Person { name: string; age: i32 }
const people: Person[] = [];
export const list = query((_: Ctx, from: i32): Person[] => people.slice(from));
export const add = action((_, person: Person) => { people.push(person); return people.length; }, {
  invalidates: [list],
});
export const total = (): number => people.length;
";
const MAIN: &str = "import { total } from \"./people.server.ts\";
export default { fetch: () => new Response(`${[total()].length}`) };
";

/// What an agent asks `rt mcp` for the server functions.
const LISTED: &str = concat!(
    r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","#,
    r#""params":{"name":"rt_server_functions","arguments":{}}}"#
);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Adds the files of `folder` to `provider`, in the folder `at`.
fn add_files(provider: &mut MemoryProvider, folder: &Path, at: &Path) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let entry = entry.expect("an entry");
        let (path, at) = (entry.path(), at.join(entry.file_name()));
        if path.is_dir() {
            add_files(provider, &path, &at);
        } else {
            provider.insert_file(&at.to_string_lossy(), fs::read(&path).expect("a file"));
        }
    }
}

/// Checks a project with the standard library of the repository.
fn check(files: &[(&str, &str)]) -> Analysis {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/p/{path}"), text.as_bytes().to_vec());
    }
    add_files(&mut provider, &root().join("std"), &project::toolchain().join("std"));
    let manifest = manifest::read("[package]\nname = \"p\"\nversion = \"0.1.0\"\n", 0).expect("a right manifest");
    let project = project::Project { folder: "/p".into(), manifest };
    analyse(&project, &[], Threads(1), &provider).expect("a project")
}

/// A project with a toolchain that has the standard library of the repository.
fn on_disk(files: &[(&str, &str)]) -> Project {
    let project = Project::app(files);
    project.write("toolchain/bin/keep", b"");
    fs::copy(env!("CARGO_BIN_EXE_rt"), project.0.join("toolchain/bin/rt")).expect("the program");
    symlink(root().join("std"), project.0.join("toolchain/std")).expect("the library");
    project
}

#[test]
fn the_executable_says_its_functions() {
    let analysis = check(&[("src/main.ts", MAIN), ("src/people.server.ts", SERVER)]);
    assert_eq!(analysis.checked.diagnostics, []);
    let section = rtc_driver::functions(&analysis.checked.program);
    let lines: Vec<Vec<&str>> = section.lines().map(|line| line.split('\t').collect()).collect();
    let shown: Vec<&[&str]> = lines.iter().map(|line| &line[1..]).collect();
    let file = "src/people.server.ts";
    assert_eq!(shown, [["action", file, "add"], ["query", file, "list"]]);
    assert!(lines.iter().all(|line| line[0].len() == 13), "{section}");
}

/// `dist/build.json` is also what `--rt-info` prints.
#[test]
fn the_manifest_has_the_functions_and_the_features_of_the_build() {
    let project = on_disk(&[("src/main.ts", MAIN), ("src/people.server.ts", SERVER)]);
    toolchain::install(&project);
    install_start(&project, &BTreeSet::new());
    let missing = undefined(&project.rt("build --target linux-arm64"));
    install_start(&project, &missing);
    let written = || {
        let ran = project.rt("build --target linux-arm64");
        assert_eq!(ran.code, 0, "{}", ran.err);
        fs::read_to_string(project.0.join("dist/build.json")).expect("the manifest")
    };
    let analysis = check(&[("src/main.ts", MAIN), ("src/people.server.ts", SERVER)]);
    let section = rtc_driver::functions(&analysis.checked.program);
    let names: Vec<String> =
        section.lines().filter_map(|line| line.split_once('\t')).map(|(name, _)| format!("\"{name}\"")).collect();
    assert_eq!(names.len(), 2);
    let functions = format!("\"functions\":[{}]", names.join(","));
    let manifest = written();
    assert!(manifest.contains(&functions) && manifest.contains("\"features\":[]"), "{manifest}");
    let settings = fs::read_to_string(project.0.join("rt.toml")).expect("the settings");
    project.write("rt.toml", format!("{settings}\n[features]\nrtx = true\n").as_bytes());
    let manifest = written();
    assert!(manifest.contains(&functions) && manifest.contains("\"features\":[\"rtx\"]"), "{manifest}");
}

#[test]
fn a_program_with_functions_is_lowered() {
    let project = on_disk(&[("src/main.ts", MAIN), ("src/people.server.ts", SERVER)]);
    assert_eq!(project.rt("check --quiet"), Ran::new(0, "", ""));
    let ran = project.rt("build --emit ir");
    assert_eq!((ran.code, &*ran.err), (0, ""));
    let written = ran.out.lines().find(|path| path.contains("functions")).expect("the module of the functions");
    let text = fs::read_to_string(project.0.join(written)).expect("the module");
    assert!(text.contains("withFunctions"), "{text}");
}

#[test]
fn an_output_of_a_class_has_no_form_in_json() {
    let page = "export default { fetch: (): Response => new Response(\"page\") };\n";
    let made = "import { type Ctx, query } from \"rt:http\";\nclass Person { constructor(readonly name: string) {} }\n";
    let given = "import { type Ctx, query } from \"rt:http\";\ninterface Person { readonly name: string }\n";
    let codes = |server: &str| {
        let found = check(&[("src/main.ts", page), ("src/people.server.ts", server)]).found;
        found.iter().map(|one| one.code).collect::<Vec<_>>()
    };
    let class = format!("{made}export const first = query((_: Ctx) => new Person(\"Ana\"));\n");
    let object = format!("{given}export const first = query((_: Ctx): Person => ({{ name: \"Ana\" }}));\n");
    assert_eq!(codes(&class), ["fn::not-serializable"]);
    assert_eq!(codes(&object), [""; 0]);
}

/// The functions are between the server and the application, whose `fetch` still has the arena of its request.
#[test]
fn what_a_request_of_the_application_makes_is_in_its_arena() {
    let ran = on_disk(&[("src/main.ts", MAIN), ("src/people.server.ts", SERVER)]).rt("build --explain src/main.ts:2");
    let array = ran.out.lines().find(|line| line.contains(": array ")).unwrap_or_default();
    assert!(array.contains(" in the arena: "), "{}{}", ran.out, ran.err);
}

#[test]
fn an_agent_reads_the_server_functions() {
    let project = on_disk(&[("src/main.ts", MAIN), ("src/people.server.ts", SERVER)]);
    let mut command = Command::new(project.0.join("toolchain/bin/rt"));
    command.arg("mcp").current_dir(&project.0).env("XDG_CACHE_HOME", project.0.join("user-cache"));
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("rt starts");
    child.stdin.take().expect("an input").write_all(format!("{LISTED}\n").as_bytes()).expect("the message");
    let out = String::from_utf8(child.wait_with_output().expect("rt ends").stdout).expect("UTF-8");
    let add = r#"{"name":"add","kind":"action","file":"src/people.server.ts","input":"Person","output":"number"}"#;
    let list = r#"{"name":"list","kind":"query","file":"src/people.server.ts","input":"i32","output":"Person[]"}"#;
    assert!(out.contains(&format!(r#""structuredContent":{{"functions":[{add},{list}]}}"#)), "{out}");
}
