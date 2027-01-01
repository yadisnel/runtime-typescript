//! Many changes of a project, one after another, with what the builds before left of the check of the library: after each
//! one, the diagnostics and the IR are those of a build that starts with nothing.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use rt_project::analysis::analyse_with;
use rt_project::assets::Making;
use rt_project::pool::{Threads, deep};
use rt_project::{manifest, project};
use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_assets::image::Kept;
use rtc_ir::printer::print;
use rtc_resolve::provider::MemoryProvider;
use rtc_types::Library;

const MANIFEST: &str = "[package]\nname = \"p\"\nversion = \"0.1.0\"\n";

const MAIN: &str = "import { shown } from \"./shown.ts\";\n\
    export default { fetch: () => new Response(shown([1, 2])) };\n";
const SHOWN: &str = "import { total } from \"./total.ts\";\nexport function shown(list: number[]): string {\n  \
    return `${total(list)} of ${list.length}`;\n}\n";
const TOTAL: &str = "export interface Kind { name: string }\n\
    export function total(list: number[]): number {\n  return list.reduce((sum, one) => sum + one, 0);\n}\n\
    export function largest(list: number[]): Kind {\n  return { name: String(Math.max(...list)) };\n}\n";

/// A change: what it is, and the files with their new texts, or without one when they are deleted.
type Change = (&'static str, &'static [(&'static str, Option<&'static str>)]);

/// The changes, and whether the library that the build before left serves after each one.
const CHANGES: [(Change, bool); 14] = [
    (
        (
            "a body",
            &[(
                "shown.ts",
                Some(
                    "import { total } from \"./total.ts\";\nexport function shown(list: number[]): string {\n  \
                     const twice = list.map((one) => ({ one, two: one * 2 }));\n  \
                     return `${total(twice.map((both) => both.two))} in ${list.length}`;\n}\n",
                ),
            )],
        ),
        true,
    ),
    (
        (
            "an exported type",
            &[(
                "total.ts",
                Some(
                    "export interface Kind { name: string; size: number }\n\
                     export function total(list: number[]): number {\n  let sum = 0;\n  \
                     for (const one of list) sum += one;\n  return sum;\n}\n\
                     export function largest(list: number[]): Kind {\n  \
                     return { name: String(Math.max(...list)), size: list.length };\n}\n",
                ),
            )],
        ),
        true,
    ),
    (
        (
            "a function that another module starts to use",
            &[(
                "shown.ts",
                Some(
                    "import { largest, total } from \"./total.ts\";\n\
                     export function shown(list: number[]): string {\n  const most = largest(list);\n  \
                     return `${total(list)} ${most.name} ${most.size}`;\n}\n",
                ),
            )],
        ),
        true,
    ),
    (
        (
            "an error",
            &[(
                "shown.ts",
                Some(
                    "import { total } from \"./total.ts\";\nexport function shown(list: string[]): string {\n  \
                     return `${total(list)}`;\n}\n",
                ),
            )],
        ),
        true,
    ),
    (("its repair", &[("shown.ts", Some(SHOWN))]), true),
    (
        (
            "an import of a module that the program had",
            &[(
                "shown.ts",
                Some(
                    "import { Deque } from \"rt:collections\";\nimport { total } from \"./total.ts\";\n\
                     export function shown(list: number[]): string {\n  const all = new Deque<number>();\n  \
                     for (const one of list) all.pushBack(one);\n  return `${total([...all])}`;\n}\n",
                ),
            )],
        ),
        true,
    ),
    (
        (
            "an import of a new module of the library",
            &[(
                "shown.ts",
                Some(
                    "import { i64 } from \"rt:num\";\n\
                     export function shown(list: number[]): string {\n  return `${i64(list.length)}`;\n}\n",
                ),
            )],
        ),
        false,
    ),
    (
        (
            "a new file",
            &[
                ("more.ts", Some("export class More { constructor(readonly of: Map<string, number>) {} }\n")),
                (
                    "shown.ts",
                    Some(
                        "import { More } from \"./more.ts\";\nexport function shown(list: number[]): string {\n  \
                         const more = new More(new Map(list.map((one) => [`${one}`, one])));\n  \
                         return `${more.of.size}`;\n}\n",
                    ),
                ),
            ],
        ),
        false,
    ),
    (
        (
            "a body beside it",
            &[(
                "more.ts",
                Some(
                    "export class More {\n  #size = 1;\n  constructor(readonly of: Map<string, number>) {\n    \
                     this.#size += of.size;\n  }\n  get size(): number {\n    return this.#size;\n  }\n}\n",
                ),
            )],
        ),
        true,
    ),
    (("a deleted file", &[("more.ts", None), ("shown.ts", Some(SHOWN))]), false),
    (
        (
            "a comment",
            &[(
                "main.ts",
                Some(
                    "import { shown } from \"./shown.ts\";\n// Two numbers.\nexport default { fetch: () => new Response(shown([1, 2])) };\n",
                ),
            )],
        ),
        true,
    ),
    (
        (
            "a class that extends one of the library",
            &[(
                "shown.ts",
                Some(
                    "import { total } from \"./total.ts\";\nclass Late extends Headers {\n  get(name: string): string | null {\n    \
                     return super.get(name) ?? \"none\";\n  }\n}\n\
                     export function shown(list: number[]): string {\n  \
                     return `${new Late().get(\"a\")} ${total(list)}`;\n}\n",
                ),
            )],
        ),
        true,
    ),
    (
        (
            "a strict rule that is broken",
            &[(
                "shown.ts",
                Some(
                    "import { total } from \"./total.ts\";\n\
                     export function shown(list: number[]): string {\n  var all = total(list);\n  \
                     for (const one of list) all += one;\n  return `${all}`;\n}\n",
                ),
            )],
        ),
        true,
    ),
    (("its own repair", &[("shown.ts", Some(SHOWN))]), true),
];

/// No build came before.
struct Nothing;

impl Kept for Nothing {
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn write(&self, _: &str, _: &[u8]) {}
}

/// The files of `folder`, by their place in the folder `at`.
fn files_of(folder: &Path, at: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let entry = entry.expect("an entry");
        let (path, at) = (entry.path(), at.join(entry.file_name()));
        if path.is_dir() {
            files_of(&path, &at, out);
        } else {
            out.push((at, fs::read(&path).expect("a file")));
        }
    }
}

/// The diagnostics of the project, and the IR of its modules when it has none.
fn built(library: &Library, own: &BTreeMap<&str, &str>, std: &[(PathBuf, Vec<u8>)]) -> (Vec<String>, String) {
    let mut provider = MemoryProvider::default();
    for (at, text) in std {
        provider.insert_file(&at.to_string_lossy(), text.clone());
    }
    for (path, text) in own {
        provider.insert_file(&format!("/p/src/{path}"), text.as_bytes().to_vec());
    }
    let manifest = manifest::read(MANIFEST, 0).expect("a right manifest");
    let project = project::Project { folder: "/p".into(), manifest };
    let making = (Threads(2), Making::Whole { kept: &Nothing, library });
    deep(|| {
        let mut analysis = analyse_with(&project, &[], making, &provider).expect("a project");
        let mut found: Vec<String> = analysis.found.iter().map(|one| format!("{one:?}")).collect();
        found.sort();
        if !found.is_empty() {
            return (found, String::new());
        }
        analysis.checked = analysis.checked.link();
        let names = analysis.names();
        let main = names.iter().position(|name| name == "src/main.ts").expect("a main module");
        let options = rtc_analysis::Options { handlers: vec![(main, "default".to_owned())], ..Default::default() };
        let facts = analyze(&analysis.checked.program, &options, &Here);
        let lowered = rtc_lower::lower(facts, &analysis.files(&names), rtc_lower::Options::default());
        assert_eq!(lowered.unsupported, []);
        (found, lowered.program.modules.iter().map(print).collect())
    })
}

#[test]
fn many_changes_give_what_a_whole_build_gives() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    let mut std = Vec::new();
    files_of(&root, &project::toolchain().join("std"), &mut std);
    let mut own = BTreeMap::from([("main.ts", MAIN), ("shown.ts", SHOWN), ("total.ts", TOTAL)]);
    let library = Library::default();
    let first = built(&library, &own, &std);
    assert_eq!(first, built(&Library::default(), &own, &std));
    assert_eq!((first.0.len(), library.uses()), (0, 0));
    let mut before = first;
    for ((name, files), serves) in CHANGES {
        for (path, text) in files {
            match text {
                Some(text) => own.insert(path, text),
                None => own.remove(path),
            };
        }
        let uses = library.uses();
        let after = built(&library, &own, &std);
        assert_eq!(library.uses() - uses, usize::from(serves), "{name}");
        assert!(after != before, "{name} changes something");
        assert!(after == built(&Library::default(), &own, &std), "{name}: another program or other diagnostics");
        before = after;
    }
}
