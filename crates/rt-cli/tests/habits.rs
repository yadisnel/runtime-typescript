//! The habits of other frameworks. Each folder of `crates/rtc-tests/habits/` has a program written
//! as in the other framework, what `rt check` prints for it and the same program written in rt, which has no error.
//! `RT_HABITS_BLESS=1` writes the outputs again.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use rt_doc::package::{Item, Package};
use rt_project::pool::deep;
use rt_project::project::Project;
use rtc_diag::Code;

#[path = "support/library.rs"]
mod library;

use library::{checked, modules, root, split};

/// Each contract, with the modules that export what it declares.
const CONTRACTS: [(&str, &[&str]); 50] = [
    ("api-rt-comptime.md", &["comptime"]),
    ("api-rt-num.md", &["num"]),
    ("api-rt-collections.md", &["collections"]),
    ("api-rt-bytes.md", &["bytes"]),
    ("api-rt-text.md", &["text"]),
    ("api-rt-json.md", &["json"]),
    ("api-rt-encoding.md", &["encoding"]),
    ("api-rt-time.md", &["time"]),
    ("api-rt-result.md", &["result"]),
    ("api-rt-core.md", &["core"]),
    ("api-rt-sync.md", &["sync"]),
    ("api-rt-timer.md", &["timer"]),
    ("api-rt-fs.md", &["fs"]),
    ("api-rt-net.md", &["net"]),
    ("api-rt-http-server.md", &["http"]),
    ("api-rt-http-cookies.md", &["http"]),
    ("api-rt-http-settings.md", &["http"]),
    ("api-rt-http-client.md", &["http"]),
    ("api-rt-sse.md", &["sse"]),
    ("api-rt-ws.md", &["ws"]),
    ("api-rt-mysql.md", &["mysql"]),
    ("api-rt-postgres.md", &["postgres"]),
    ("api-rt-sql.md", &["sql"]),
    ("api-rt-sqlite.md", &["sqlite"]),
    ("api-rt-cache.md", &["cache"]),
    ("api-rt-nats.md", &["nats"]),
    ("api-rt-redis.md", &["redis"]),
    ("api-rt-log.md", &["log"]),
    ("api-rt-cli.md", &["cli"]),
    ("api-rt-config.md", &["config"]),
    ("api-rt-ui.md", &["ui"]),
    ("api-islands.md", &["ui"]),
    ("api-forms.md", &["http", "ui"]),
    ("api-assets.md", &["ui"]),
    ("api-jobs.md", &["http"]),
    ("api-server-functions.md", &["http"]),
    ("api-rt-crypto.md", &["crypto"]),
    ("api-rt-auth.md", &["auth"]),
    ("api-rt-validate.md", &["validate"]),
    ("api-rt-i18n.md", &["i18n"]),
    ("api-rt-mail.md", &["mail"]),
    ("api-rt-storage.md", &["storage"]),
    ("api-observability.md", &["metrics", "trace"]),
    ("api-insights.md", &["http"]),
    ("api-lifecycle.md", &["http"]),
    ("api-rt-test.md", &["test"]),
    ("api-rt-ffi.md", &["ffi"]),
    ("api-cache.md", &["cache"]),
    ("api-router.md", &["ui"]),
    ("api-metadata.md", &["ui"]),
    ("api-content.md", &["content"]),
];

/// The contracts with symbols that the library does not have yet: those of the specifications with tasks to do.
const NOT_WHOLE: [&str; 1] = ["api-rt-ui.md"];

/// The declarations of the modules, as their contracts write them.
const DECLARED: &str = "crates/rtc-tests/std";

/// The module that only the code of the compiler imports, which the documentation leaves out.
const OF_COMPILER: &str = "ffi";

/// What a contract writes that is no export of a module: the exports of a route, its options and its files, the tables of
/// `rt.toml`, and the namespace of the elements, which `contracts/api-rt-ui.md` describes with a comment.
const NOT_EXPORTS: [&str; 6] = ["export ", "declare ", "route option ", "src/", "[", "namespace "];

/// The folder with what a contract is compared with: the declarations of a module, or the module without them.
fn declared_folder(name: &str) -> PathBuf {
    let declared = root().join(DECLARED).join(name);
    if declared.join("mod.ts").is_file() { declared } else { root().join("std").join(name) }
}

/// A text with one space where it has any white space.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The symbols of a contract: the name of each heading and the code under it.
fn symbols(contract: &str) -> Vec<(String, String)> {
    let sections = contract.split("\n### `").skip(1);
    sections
        .filter_map(|section| {
            let (name, rest) = section.split_once('`')?;
            let (_, code) = rest.split_once("```ts\n")?;
            let (code, _) = code.split_once("\n```")?;
            let is_name = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
            is_name.then(|| (name.to_owned(), flat(code)))
        })
        .collect()
}

/// Whether the text of a module declares a symbol with the signature of its contract.
fn declares(module: &str, name: &str, code: &str) -> bool {
    let code = code.strip_prefix("function ").unwrap_or(code);
    let member = code.strip_prefix("const ").map(|rest| format!("readonly {rest}"));
    // A function that is a member of an object, or the object itself when it can be called.
    let last = name.rsplit('.').next().unwrap_or(name);
    let signature = code.find(['<', '(']).map_or("", |at| &code[at..]);
    let named = !signature.is_empty()
        && (module.contains(&format!(" {last}{signature}")) || module.contains(&format!(" {last}: {{ {signature}")));
    // The constructor of a class comes with the class, and its other members under their own names.
    let class = code.strip_prefix("class ").and_then(|rest| rest.strip_suffix(" }"));
    named
        || module.contains(code)
        || member.is_some_and(|member| module.contains(&member))
        || class.is_some_and(|class| module.contains(&format!("class {class}")))
}

#[test]
fn the_declarations_are_those_of_the_contracts() {
    let mut problems = Vec::new();
    for (contract, exporting) in CONTRACTS {
        let text = fs::read_to_string(root().join("contracts").join(contract)).expect("the contract");
        let of_module = |name: &&str| fs::read_to_string(declared_folder(name).join("mod.ts")).expect("the module");
        let modules: Vec<String> = exporting.iter().map(|name| flat(&of_module(name))).collect();
        let symbols = symbols(&text);
        assert!(!symbols.is_empty(), "{contract} has no symbols");
        for (name, code) in symbols {
            let is_export = !NOT_EXPORTS.iter().any(|start| code.starts_with(start));
            // The forms of a function that has several are declared one by one.
            let has_all = |module: &String| code.split("; function ").all(|form| declares(module, &name, form));
            if is_export && !modules.iter().any(has_all) {
                problems.push(format!("{contract}: {name}: {code}"));
            }
        }
    }
    assert!(problems.is_empty(), "not in the declarations:\n{}", problems.join("\n"));
}

/// Whether the documentation of a module has a symbol of its contract, by itself or in what it is a member of.
fn is_told(items: &[&Item], name: &str) -> bool {
    let words = |item: &Item| -> Vec<String> {
        item.signature.split(|c: char| !c.is_alphanumeric() && c != '_').map(str::to_owned).collect()
    };
    let has = |item: &Item, own: &str| {
        words(item).iter().any(|word| word == own) || item.members.iter().any(|member| member.own_name() == own)
    };
    if let Some((of, own)) = name.split_once(".prototype.") {
        let Some(owner) = items.iter().find(|item| item.name == of) else {
            // A class that nothing exports has no entry, and its members are in those that extend it.
            return items.iter().any(|item| has(item, own));
        };
        // The members of a type that is one of several classes are those of the classes.
        let parts = words(owner);
        return has(owner, own) || items.iter().any(|item| parts.contains(&item.name) && has(item, own));
    }
    let owner = name.rsplit_once('.');
    items.iter().any(|item| item.name == name || owner.is_some_and(|(of, own)| item.name == of && has(item, own)))
}

/// The symbols of a contract that the documentation of the library does not have.
fn untold(library: &Package, contract: &str, exporting: &[&str]) -> Vec<String> {
    let text = fs::read_to_string(root().join("contracts").join(contract)).expect("the contract");
    let is_of = |name: &str| exporting.iter().any(|own| name.split('/').next() == Some(&format!("rt:{own}")));
    let of_modules = library.modules.iter().filter(|module| is_of(&module.name));
    let items: Vec<&Item> = of_modules.flat_map(|module| &module.items).collect();
    let is_export = |code: &str| !NOT_EXPORTS.iter().any(|start| code.starts_with(start));
    let symbols = symbols(&text).into_iter().filter(|(_, code)| is_export(code));
    symbols.map(|(name, _)| name).filter(|name| !is_told(&items, name)).collect()
}

#[test]
fn the_documentation_of_the_library_has_the_symbols_of_the_contracts() {
    let project = Project::find(&root().join("std"), None).expect("the project of the library");
    let library = Package::of(&project, false);
    let mut problems = Vec::new();
    for (contract, exporting) in CONTRACTS.into_iter().filter(|(_, modules)| *modules != [OF_COMPILER]) {
        let missing = untold(&library, contract, exporting);
        if missing.is_empty() == NOT_WHOLE.contains(&contract) {
            problems.push(format!("{contract}: {}", missing.join(" ")));
        }
    }
    assert!(problems.is_empty(), "the documentation lacks, or has now whole:\n{}", problems.join("\n"));
}

#[test]
fn every_module_has_a_contract_and_checks() {
    let known: BTreeSet<&str> = CONTRACTS.iter().flat_map(|(_, modules)| modules.iter().copied()).collect();
    let modules = modules();
    assert_eq!(modules.iter().map(String::as_str).collect::<BTreeSet<_>>(), known);
    let imports: Vec<String> =
        modules.iter().map(|name| format!("import * as {name}_ from \"rt:{name}\";\n")).collect();
    let main = format!("{}export type Used = [typeof {}_];\n", imports.concat(), modules.join("_, typeof "));
    let (own, library, _) = deep(|| split(library::check(&[("src/main.ts".to_owned(), main)])));
    let wrong: Vec<_> = own.iter().chain(&library).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The files of a project whose one program is the file at `path`.
fn project(path: &Path) -> Vec<(String, String)> {
    let name = path.file_name().expect("a name").to_string_lossy().into_owned();
    let text = fs::read_to_string(path).expect("the program");
    vec![
        ("src/main.ts".to_owned(), format!("export * from \"./{}\";\n", name.split('.').next().expect("a name"))),
        (format!("src/{name}"), text),
    ]
}

/// The program called `name` of a folder, `.ts` or `.tsx`.
fn program(folder: &Path, name: &str) -> PathBuf {
    let paths = [format!("{name}.ts"), format!("{name}.tsx")].map(|file| folder.join(file));
    let found = paths.into_iter().find(|path| path.is_file());
    found.unwrap_or_else(|| panic!("{} has no program `{name}`", folder.display()))
}

/// What is wrong with the suite's folder of a habit.
fn problem(code: Code, folder: &Path, bless: bool) -> Option<String> {
    let name = code.name();
    let (codes, output) = checked(&project(&program(folder, "habit")));
    if codes.is_empty() || codes.iter().any(|found| !found.starts_with("habit::")) || !codes.contains(&name) {
        return Some(format!("{name}: the program gives {codes:?}\n{output}"));
    }
    let (codes, errors) = checked(&project(&program(folder, "rt")));
    if !codes.is_empty() {
        return Some(format!("{name}: the program in rt gives {codes:?}\n{errors}"));
    }
    let path = folder.join("habit.expected");
    if bless {
        fs::write(&path, &output).expect("the output");
    }
    let expected = fs::read_to_string(&path).unwrap_or_default();
    (expected != output).then(|| format!("{name}: {}\n{output}", path.display()))
}

#[test]
fn every_habit_has_a_program_and_its_rt_version() {
    let folder = root().join("crates/rtc-tests/habits");
    let bless = std::env::var_os("RT_HABITS_BLESS").is_some();
    let codes = || Code::all().filter_map(|code| Some((code, code.name().strip_prefix("habit::")?)));
    let problems: Vec<String> =
        deep(|| codes().filter_map(|(code, name)| problem(code, &folder.join(name), bless)).collect());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    let known: BTreeSet<String> = codes().map(|(_, name)| name.to_owned()).collect();
    let folders = fs::read_dir(&folder).expect("the suite").map(|entry| entry.expect("a folder").file_name());
    assert_eq!(folders.map(|name| name.to_string_lossy().into_owned()).collect::<BTreeSet<_>>(), known);
}

/// The codes of a program of one file.
fn codes(name: &str, text: &str) -> Vec<&'static str> {
    let main = format!("export * from \"./{}\";\n", name.split('.').next().expect("a name"));
    deep(|| checked(&[("src/main.ts".to_owned(), main), (format!("src/{name}"), text.to_owned())]).0)
}

#[test]
fn what_the_module_declares_is_no_habit() {
    let globals = "const process = { env: { PORT: \"1\" } };\nclass Buffer { static from(text: string): string { return text; } }\n\
        export const port: string = process.env.PORT;\nexport const text: string = Buffer.from(\"a\");\n";
    assert_eq!(codes("own.ts", globals), Vec::<&str>::new());
    let shadowed = "import { useState } from \"react\";\nexport const own = (useState: (n: number) => number): number => useState(1);\n";
    assert_eq!(codes("own.ts", shadowed), ["module::not-declared"]);
    let names = "export const useState = (n: number): number => n;\nexport const n: number = useState(1);\n\
        export function answer(req: string, res: string): string { return req + res; }\n\
        export const text: string = \"use client\";\n";
    assert_eq!(codes("own.ts", names), Vec::<&str>::new());
}

#[test]
fn an_import_without_a_habit_keeps_its_error() {
    assert_eq!(codes("a.ts", "import { memo } from \"react\";\nexport const a = memo;\n"), ["module::not-declared"]);
    assert_eq!(
        codes("a.ts", "import { sep } from \"node:buffer\";\nexport const a = sep;\n"),
        ["module::unsupported-scheme"]
    );
}

#[test]
fn what_a_framework_exports_is_a_habit() {
    let router = "import { Router } from \"express\";\nexport const a = Router();\n";
    assert_eq!(codes("a.ts", router), ["habit::express-app"]);
    let hooks = "import React, { useRef } from \"react\";\nexport const useA = () => [useRef(1), React.useId()];\n";
    assert_eq!(codes("a.ts", hooks), ["habit::react-hook", "habit::react-hook"]);
    let paths = "import Image from \"next/image\";\nimport { Link } from \"@remix-run/react\";\n\
        export const A = () => <Link to=\"/a\"><Image src=\"/a.png\" alt=\"\" /></Link>;\n";
    assert_eq!(codes("a.tsx", paths), ["habit::next-import", "habit::remix-import"]);
    let other = "import { a } from \"nextcloud\";\nexport const b = a;\n";
    assert_eq!(codes("a.ts", other), ["module::not-declared"]);
}

#[test]
fn an_event_handler_is_a_habit_only_in_a_module_of_react_without_islands() {
    let button = "export const Save = () => <button onClick={() => {}} title={\"a\"} hidden>Save</button>;\n";
    let react = format!("import React from \"react\";\n{button}");
    assert_eq!(codes("save.tsx", &react), ["habit::react-event-handler"]);
    let rt = format!("import {{ signal }} from \"rt:ui\";\nexport const [n] = signal(0);\n{button}");
    assert_eq!(codes("save.tsx", &rt), ["ui::client-only"]);
    let both = format!("import {{ island }} from \"rt:ui\";\n{react}export const Other = island(Save);\n");
    assert_eq!(codes("save.tsx", &both), ["module::not-declared"]);
}

#[test]
fn a_habit_inside_another_of_its_kind_is_part_of_it() {
    let nested = "import { z } from \"zod\";\nexport const a = z.object({ b: z.object({ c: z.string() }).optional() });\n\
        export const d = z.array(z.string());\n";
    assert_eq!(codes("a.ts", nested), ["habit::zod-schema", "habit::zod-schema"]);
}
