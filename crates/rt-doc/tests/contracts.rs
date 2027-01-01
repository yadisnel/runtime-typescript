//! The documentation of the standard library against the contracts of `contracts/`: every name that a contract gives to
//! the programs has an entry, so what `rt doc --llms` writes is whole and no contract promises what is not there.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use rt_doc::package::Package;
use rt_project::project::Project;

/// The contracts whose names no program imports: the functions between compiled code and the runtime, the commands, the
/// editor, the registry, and the classes of ECMAScript.
const OF_OTHERS: [&str; 20] = [
    "api-acme",
    "api-backend",
    "api-bench",
    "api-dependencies",
    "api-distribution",
    "api-errors",
    "api-ffi",
    "api-fmt-lint",
    "api-lifecycle",
    "api-llvm",
    "api-lsp",
    "api-native-modules",
    "api-process",
    "api-registry",
    "api-rt-abi",
    "api-rt-dev",
    "api-rt-ffi",
    "api-rtx",
    "api-test-process",
    "api-weak-cells",
];

/// What the files of a route export, which the library reads and does not declare, and the names of every module of a
/// project, which `rt-env.d.ts` has, with what it adds to those of the language.
const OF_THE_PROGRAM: [&str; 13] = [
    "Error",
    "ErrorConstructor",
    "JSX.Element",
    "JSX.IntrinsicElements",
    "ImportMeta",
    "RtEnv",
    "comptime",
    "generateMetadata",
    "loader",
    "metadata",
    "paths",
    "prerender",
    "revalidate",
];

/// The unions of classes and the class that nothing can import, whose members are in the entries of those classes.
const OF_CLASSES: [(&str, &[&str]); 3] = [
    ("Result", &["Ok", "Err"]),
    ("Option", &["Some", "None"]),
    ("ServerFunction", &["AnyAction", "AnyQuery", "Stream"]),
];

/// What every error has, which the documentation of a class that extends `Error` does not repeat.
const OF_ERRORS: [&str; 3] = ["code", "message", "name"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Whether a heading is a name of a program, which `rt test`, `[limits]` and `sitemap.ts` are not.
fn is_name(heading: &str) -> bool {
    let is_word = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$');
    let name = heading.split_once(".[Symbol.").map_or(heading, |(owner, _)| owner);
    let is_file = Path::new(name).extension().is_some_and(|end| end == "ts" || end == "tsx");
    name.split('.').all(is_word) && !is_file
}

/// The names that a contract heads its parts with, as the documentation writes them. The code after the one of a setting
/// of `rt.toml` starts with its table.
fn names(contract: &str) -> Vec<String> {
    let parts = contract.split("\n### `").skip(1).filter_map(|part| part.split_once("`\n"));
    let is_setting = |text: &str| text.split_once("```ts\n").is_some_and(|(_, code)| code.starts_with('['));
    let own = parts.filter(|(heading, text)| is_name(heading) && !is_setting(text));
    own.map(|(name, _)| name.replace(".prototype.", ".")).collect()
}

/// Whether the documentation has `name`: by itself, or in each of the classes that it is of.
fn has(shown: &HashMap<&str, &str>, name: &str) -> bool {
    if shown.contains_key(name) {
        return true;
    }
    let Some((owner, member)) = name.split_once('.') else { return false };
    let is_error = shown.get(owner).is_some_and(|signature| signature.contains(" extends Error"));
    let in_all = |classes: &[&str]| classes.iter().all(|class| shown.contains_key(&*format!("{class}.{member}")));
    (is_error && OF_ERRORS.contains(&member))
        || OF_CLASSES.iter().any(|(union, classes)| *union == owner && in_all(classes))
}

/// The contracts with names for the programs, each with its name.
fn contracts() -> Vec<(String, String)> {
    let files = fs::read_dir(root().join("contracts")).expect("the contracts");
    let one = |file: std::io::Result<fs::DirEntry>| {
        let path = file.expect("a file").path();
        let stem = path.file_stem()?.to_str()?.to_owned();
        let is_of_others = OF_OTHERS.contains(&stem.as_str()) || stem.starts_with("api-rt-abi-");
        let is_told = stem.starts_with("api-") && !is_of_others;
        is_told.then(|| (stem, fs::read_to_string(&path).expect("the contract")))
    };
    let mut all: Vec<_> = files.filter_map(one).collect();
    all.sort();
    all
}

#[test]
fn every_name_that_a_contract_gives_to_programs_is_in_the_documentation() {
    let library = Project::find(&root().join("std"), None).expect("the project of the library");
    let package = Package::of(&library, false);
    let items = package.modules.iter().flat_map(|module| &module.items);
    let shown: HashMap<&str, &str> = items
        .flat_map(|item| std::iter::once(item).chain(&item.members))
        .map(|item| (item.name.as_str(), item.signature.as_str()))
        .collect();
    let of_program: HashSet<&str> = OF_THE_PROGRAM.into();
    let (mut missing, mut count) = (Vec::new(), 0);
    for (contract, text) in contracts() {
        let all = names(&text);
        count += all.len();
        let absent = all.into_iter().filter(|name| !of_program.contains(name.as_str()) && !has(&shown, name));
        missing.extend(absent.map(|name| format!("{contract}: {name}")));
    }
    assert!(count > 1000, "the contracts have {count} names");
    assert!(missing.is_empty(), "{} names have no entry:\n{}", missing.len(), missing.join("\n"));
}
