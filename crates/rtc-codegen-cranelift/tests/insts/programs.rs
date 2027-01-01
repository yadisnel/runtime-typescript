//! The programs of `crates/rtc-tests/lower`, `crates/rtc-tests/std` and `crates/rtc-tests/overflow`, lowered and with
//! their preemption points. Those of `overflow`, those with a line that starts with `// @environment` and those that
//! import a module of the standard library see the native
//! types of `rt-env.d.ts`.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use rtc_analysis::analyze;
use rtc_analysis::escape::Region;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::parallel::Here;
use rtc_ir::Program;
use rtc_ir::printer::print;
use rtc_lower::{
    Lowered as Lowering, Options, async_sm, frames, inline, lower, module_functions, module_numbers, preempt,
    stack_check, unread,
};
use rtc_resolve::entries::{Entries, Entry, EntryKind};
use rtc_resolve::graph::{GraphModule, build};
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::{Context, Root};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{Checked, File, Linked, check, check_linked};

use super::{Test, cases, covered};

const ENVIRONMENT: &str = include_str!("../../../rt-project/templates/new/rt-env.d.ts");

/// The message of an error, from the first line of the program: the runtime function that throws it and what it is
/// given, or the name of a binding read too early.
fn message(thrown: &str) -> String {
    match thrown.split_once(": ") {
        Some(("rt_index_gap_fail", given)) => {
            let (index, length) = given.split_once(' ').expect("an index and a length");
            format!("The index {index} is past the end of an array of length {length}")
        }
        Some(("rt_null_assertion_fail", _)) => "The value is null or undefined".to_owned(),
        Some(("rt_property_type_fail", "")) => "The properties of this object are not known".to_owned(),
        Some(("rt_property_type_fail", name)) => {
            format!("The property '{name}' holds a value that its type does not admit")
        }
        Some(("rt_cast_fail", name)) => format!("The value is not of the type '{name}'"),
        None if thrown == "ERR_INT_OVERFLOW" => "The result does not fit in its integer type".to_owned(),
        _ => format!("Cannot access '{thrown}' before initialization"),
    }
}

/// The module `<name>.ts` of each line `// @data: <name> <path>`: its constant `text` is the file at that path of the
/// repository, which programs do not read by themselves. A file `.ts` is the module, which several programs share.
fn data(text: &str) -> impl Iterator<Item = (String, String)> {
    text.lines().filter_map(|line| line.strip_prefix("// @data: ")).map(|asked| {
        let (name, path) = asked.split_once(' ').expect("a name and a path");
        let text = std::fs::read_to_string(root().join(path)).expect("a file of data");
        let is_module = Path::new(path).extension().is_some_and(|extension| extension == "ts");
        (format!("{name}.ts"), if is_module { text } else { format!("export const text = {text:?};\n") })
    })
}

/// The files of a program: one per `// @filename: <name>` line, or the whole text as `main.ts`.
fn files(text: &str) -> Vec<(String, String)> {
    let named = |part: &str| part.split_once('\n').map(|(name, text)| (name.trim().to_owned(), text.to_owned()));
    let files: Vec<(String, String)> = text.split("// @filename: ").skip(1).filter_map(named).collect();
    if files.is_empty() { vec![("main.ts".to_owned(), text.to_owned())] } else { files }
}

/// What a program that ends the process writes, from its first line. The test gives it a wrong annotation: every object
/// literal goes to the arena.
pub fn abort(text: &str) -> Option<&str> {
    text.lines().next().and_then(|line| line.strip_prefix("// @aborts: "))
}

/// How a program is lowered.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Build {
    /// For a development build.
    Development,
    /// For a release build.
    Release,
    /// For a development build, with every variable of type `number` in a double.
    Doubles,
}

impl Build {
    pub const ALL: [Self; 3] = [Self::Development, Self::Release, Self::Doubles];

    /// The second argument of the process that runs a program so, and the end of the name of its test.
    pub fn name(self) -> &'static str {
        match self {
            Self::Development => "",
            Self::Release => "--release",
            Self::Doubles => "--doubles",
        }
    }
}

/// The builds of the program at `path`: both for one of `overflow`, for one with an output of its own in a release build
/// or unlike that of JavaScript, and for one with a `debugger`, and every one for a program of numbers. The others have the `usual` one, which takes
/// the place of the development one in them all.
pub fn builds(path: &Path, usual: Build) -> Vec<Build> {
    let is_in = |name: &str| path.parent().is_some_and(|folder| folder.ends_with(name));
    let mut builds = if is_in("numbers") {
        Build::ALL.to_vec()
    } else if is_in("overflow")
        || ["release.out", "rt.out"].iter().any(|own| path.with_extension(own).is_file())
        || super::scripts::has_debugger(path)
    {
        vec![Build::Development, Build::Release]
    } else {
        vec![Build::Development]
    };
    if usual != Build::Development {
        builds.retain(|build| ![Build::Development, usual].contains(build));
        builds.insert(0, usual);
    }
    builds
}

/// What a program is.
#[derive(Clone, Copy)]
pub struct Kind {
    /// It writes as it loads, and its modules are resolved as those of a project.
    pub is_script: bool,
    /// It has the native types without asking for them.
    pub is_native: bool,
}

/// The program of `files` with the types of the environment.
fn check_native(files: &[File<'_>]) -> Checked {
    let names = files.iter().enumerate().map(|(at, file)| (format!("./{}", file.name), at));
    let imports: HashMap<String, usize> = names.collect();
    let linked = files.iter().map(|file| {
        let module = parse_file(file.text.as_bytes(), FileKind::Ts).program;
        Linked { file: *file, module, imports: imports.clone() }
    });
    check_linked(linked.collect(), ENVIRONMENT)
}

/// The folder of the repository, where the standard library is.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Whether `std/` has the module `name`, and not only its declarations in `crates/rtc-tests/std`.
pub fn has_module(name: &str) -> bool {
    root().join("std").join(name).join("mod.ts").is_file()
}

/// Puts the files of a folder at `to`.
fn insert(files: &mut MemoryProvider, folder: &Path, to: &str) {
    for entry in std::fs::read_dir(folder).expect("a folder of the library") {
        let path = entry.expect("an entry").path();
        let to = format!("{to}/{}", path.file_name().expect("a name").to_string_lossy());
        if path.is_dir() {
            insert(files, &path, &to);
        } else {
            files.insert_file(&to, std::fs::read(&path).expect("a file of the library"));
        }
    }
}

/// The files of `std/` that no module of it exports and a program tests: `// @std: auth/jwks` makes `rt:auth/jwks` of
/// `std/auth/jwks.ts`.
fn inner(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter_map(|line| line.strip_prefix("// @std: "))
}

/// The modules that `main.ts` reaches, those of the standard library included, resolved as `rt build` does. A part
/// called `rt:<name>/mod.ts` is a module more of the library, and so is each file of `inner`.
fn with_library<'a>(parts: &[(String, String)], inner: impl Iterator<Item = &'a str>) -> Vec<GraphModule> {
    let mut files = MemoryProvider::default();
    insert(&mut files, &root().join("std"), "/toolchain/std");
    // A program cannot name a module of `web`; with this file, its tests can.
    files.insert_file("/toolchain/std/web/mod.ts", Vec::new());
    let mut manifest = std::fs::read_to_string(root().join("std/rt.toml")).expect("the manifest of the library");
    for file in inner {
        writeln!(manifest, "\"./{file}\" = \"{file}.ts\"").expect("a text");
        // Neither of one that is not public.
        let module = file.split('/').next().unwrap_or(file);
        if !has_module(module) {
            files.insert_file(&format!("/toolchain/std/{module}/mod.ts"), Vec::new());
        }
    }
    for (name, text) in parts {
        let path = if let Some(path) = name.strip_prefix("rt:") {
            let module = path.strip_suffix("/mod.ts").expect("the main file of a module");
            writeln!(manifest, "\"./{module}\" = \"{path}\"").expect("a text");
            format!("/toolchain/std/{path}")
        } else {
            format!("/project/{name}")
        };
        files.insert_file(&path, text.as_bytes().to_vec());
    }
    files.insert_file("/toolchain/std/rt.toml", manifest.into_bytes());
    let context = Context { project: "/project".to_owned(), toolchain: "/toolchain".to_owned(), ..Default::default() };
    let main = Entry { path: "main.ts".to_owned(), kind: EntryKind::Main, patterns: Vec::new() };
    let graph = build(&files, &context, &Entries { entries: vec![main], ..Default::default() });
    assert_eq!(graph.diagnostics, []);
    graph.modules
}

/// The checked program of `modules`, whose files are `inputs`.
fn check_modules(modules: Vec<GraphModule>, inputs: &[File<'_>]) -> Checked {
    let linked = modules.into_iter().zip(inputs).map(|(module, file)| {
        let imports = module.imports.into_iter().filter_map(|edge| Some((edge.specifier, edge.target?)));
        Linked { file: *file, module: module.program, imports: imports.collect() }
    });
    check_linked(linked.collect(), ENVIRONMENT)
}

/// The files of a program and the modules they are, when it imports the standard library or it `is_script`.
fn parts(text: &str, is_script: bool) -> (Vec<(String, String)>, Option<Vec<GraphModule>>) {
    let own: Vec<_> = files(text).into_iter().chain(data(text)).collect();
    if !is_script && !text.contains("from \"rt:") {
        return (own, None);
    }
    let modules = with_library(&own, inner(text));
    let all = modules.iter().map(|module| {
        let name = if module.root == Root::Std { format!("rt:{}", module.path) } else { module.path.clone() };
        (name, String::from_utf8(module.source.clone()).expect("a text"))
    });
    (all.collect(), Some(modules))
}

/// Looks in the code of the program for the text of each of its lines `// @has: `.
fn has_what_it_says(text: &str, program: &Program) {
    let mut asked = text.lines().filter_map(|line| line.strip_prefix("// @has: ")).peekable();
    if asked.peek().is_none() {
        return;
    }
    let code: String = program.modules.iter().map(print).collect();
    for part in asked {
        assert!(code.contains(part), "the code does not have `{part}`");
    }
}

/// Whether the program at `path` shows a divergence that is an error of compilation.
pub fn is_refused(path: &Path) -> bool {
    std::fs::read_to_string(path.with_extension("rt.out")).is_ok_and(|text| text.starts_with("error["))
}

/// The last line of a program of `crates/rtc-tests/differential`, which `cargo xtask differential` runs as it is. Here
/// `run` gives the text.
const PRINTED: [&str; 2] = ["\nconsole.log(run());\n", "\nconsole.log(await run());\n"];

pub fn read(text: &str, path: &Path, build: Build) -> Test {
    let text = PRINTED.iter().find_map(|line| text.strip_suffix(line)).unwrap_or(text);
    let is_script = super::scripts::is_script(path);
    let is_native = path.parent().is_some_and(|folder| folder.ends_with("overflow"));
    let lowered = lowered(text, build, Kind { is_script, is_native });
    let (program, places) = lowered.unwrap_or_else(|parts| panic!("the build cannot compile {parts:?}"));
    Test { program, expected: vec![("the program".to_owned(), expected(text, path, build == Build::Release))], places }
}

/// A program and the places that its code counts, by their numbers.
type Lowered = (Program, Vec<(String, u32)>);

/// The program of `text` with the function that runs it, and the places that its code counts; or what the build cannot
/// compile.
pub fn lowered(text: &str, build: Build, kind: Kind) -> Result<Lowered, Vec<String>> {
    let release = build == Build::Release;
    let (parts, modules) = parts(text, kind.is_script);
    let inputs: Vec<File<'_>> = parts.iter().map(|(name, text)| File { name, text }).collect();
    let is_native =
        kind.is_native || text.lines().any(|line| line.starts_with("// @environment") || line.starts_with("// @http"));
    let checked = match modules {
        Some(modules) => check_modules(modules, &inputs),
        None if is_native => check_native(&inputs),
        None => check(&inputs),
    };
    let checked = checked.link();
    assert_eq!(checked.diagnostics, []);
    let coverage = covered::asked(text);
    let main = parts.iter().position(|(name, _)| name == "main.ts").expect("a main.ts");
    let handlers = vec![(main, "run".to_owned())];
    let places = covered::places(coverage, &checked.program, &parts[main].1);
    let mut analysis = analyze(&checked.program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    if build == Build::Doubles {
        analysis.integers.clear();
    }
    if abort(text).is_some() {
        for ((_, kind), allocation) in &mut analysis.escape.allocations {
            if *kind == AllocationKind::Object {
                allocation.region = Region::Arena;
            }
        }
    }
    let lowered = lower(analysis, &inputs, Options { release, coverage, runs: false });
    let name = |file| checked.program.module(file).map_or("", |module| module.name.as_str());
    let unsupported =
        lowered.unsupported.iter().map(|part| format!("{} {:?}: {}", name(part.file), part.place(), part.what));
    let unsupported: Vec<String> = unsupported.collect();
    if !unsupported.is_empty() {
        return Err(unsupported);
    }
    has_what_it_says(text, &lowered.program);
    let mut program = staged(lowered, release);
    let main = program.modules.iter().find_map(|module| module.signature_of("main.ts#run")).expect("a `run`");
    program.modules.push(cases::runner(&main.ret, &program.initializers));
    Ok((program, places))
}

/// The program of `lowered` after the steps of a build, in the order that `rtc-driver` gives them.
fn staged(lowered: Lowering, release: bool) -> Program {
    let (mut program, mut inlined) = (lowered.program, lowered.inlined);
    if release {
        module_functions::run(&mut program, &mut inlined);
    }
    inline::run(&mut program, &inlined);
    if release {
        module_numbers::run(&mut program);
        unread::run(&mut program);
    }
    frames::run(&mut program);
    async_sm::split(&mut program);
    preempt::add(&mut program);
    stack_check::add(&mut program);
    program
}

/// What the program gives, or how it ends.
fn expected(text: &str, path: &Path, release: bool) -> String {
    if super::scripts::is_script(path) {
        return super::scripts::expected(path);
    }
    if abort(text).is_some() || text.contains("\n// @exits: ") {
        return "the end of the process".to_owned();
    }
    let output = |extension| std::fs::read_to_string(path.with_extension(extension)).expect("what the program gives");
    match text.lines().next().and_then(|line| line.strip_prefix("// @throws: ")) {
        _ if release && path.with_extension("release.out").is_file() => output("release.out"),
        Some(thrown) => message(thrown),
        // The program shows a divergence of JavaScript.
        None if path.with_extension("rt.out").is_file() => output("rt.out"),
        None => output("out"),
    }
}
