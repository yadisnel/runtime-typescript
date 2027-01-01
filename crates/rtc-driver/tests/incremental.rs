//! What a build compiles after a change: only the modules whose code changes,
//! and always the same bytes as a build without a cache.

use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use rtc_cache::{Kind, Store};
use rtc_codegen_common::backend::{Backend, BuildMode, CodegenError, CodegenOptions, ObjectFile, Target};
use rtc_codegen_common::type_tables::TypeFragment;
use rtc_codegen_cranelift::Cranelift;
use rtc_driver::{BuildError, Built, Driver, Shared, Stage};
use rtc_ir::parser::parse;
use rtc_ir::{Module, Program};
use rtc_types::{File, check};

// A function that calls itself is never inlined, so its code is only in its module.
const TOTAL: &str = "export function total(n: number): number {\n  if (n > 9) { return total(9); }\n  let sum = 0;\n  \
    for (let i = 0; i < n; i++) { sum += i * 2; }\n  return sum;\n}\n";
const NAMES: &str = "export function name(n: number): string {\n  if (n > 9) { return name(9); }\n  let text = \"\";\n  \
    for (let i = 0; i < n; i++) { text += \"a\"; }\n  return text;\n}\n";
const MAIN: &str = "import { total } from \"./total\";\nimport { name } from \"./names\";\n\
    export function run(): string { return name(2) + total(3); }\n";

/// Cranelift in a machine whose processor has this name.
struct Machine(&'static str);

impl Backend for Machine {
    fn compile_module(&self, module: &Module, options: &CodegenOptions) -> Result<ObjectFile, CodegenError> {
        Cranelift.compile_module(module, options)
    }

    fn compile_program_object(
        &self,
        types: &[&TypeFragment],
        program: &Program,
        options: &CodegenOptions,
    ) -> Result<ObjectFile, CodegenError> {
        Cranelift.compile_program_object(types, program, options)
    }

    fn compile_program(&self, program: &Program, options: &CodegenOptions) -> Result<Vec<ObjectFile>, CodegenError> {
        Cranelift.compile_program(program, options)
    }

    fn name(&self) -> &'static str {
        Cranelift.name()
    }

    fn processor(&self, _options: &CodegenOptions) -> String {
        self.0.to_owned()
    }
}

/// A project with its cache in a folder that is removed at the end.
struct Project {
    folder: PathBuf,
    files: Vec<(&'static str, String)>,
    options: CodegenOptions,
    toolchain: &'static str,
    processor: &'static str,
}

impl Project {
    fn new() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("rt-driver-test-{}-{number}", std::process::id()));
        let files = [("total.ts", TOTAL), ("names.ts", NAMES), ("main.ts", MAIN)];
        Self {
            folder,
            files: files.map(|(name, text)| (name, text.to_owned())).to_vec(),
            options: CodegenOptions {
                workers: NonZeroUsize::new(3).expect("three"),
                ..CodegenOptions::new(Target::Arm64, BuildMode::Development)
            },
            toolchain: "0.1.0",
            processor: "",
        }
    }

    fn change(&mut self, file: &str, from: &str, to: &str) {
        let (_, text) = self.files.iter_mut().find(|(name, _)| *name == file).expect("the file");
        assert!(text.contains(from), "{file} has no `{from}`");
        *text = text.replace(from, to);
    }

    fn try_build(&self, store: Option<&Store>) -> Result<Built, BuildError> {
        self.build_with(store, &[])
    }

    fn build_with(&self, store: Option<&Store>, shared: &[Shared]) -> Result<Built, BuildError> {
        self.build_changed(store, shared, |_| ())
    }

    /// The same, with the program changed by `change` once it is lowered.
    fn build_changed(
        &self,
        store: Option<&Store>,
        shared: &[Shared],
        change: impl FnOnce(&mut Program),
    ) -> Result<Built, BuildError> {
        let files: Vec<File<'_>> = self.files.iter().map(|(name, text)| File { name, text }).collect();
        let checked = check(&files).link();
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        let main = files.iter().position(|file| file.name == "main.ts").expect("a main.ts");
        let driver = Driver {
            backend: &Machine(self.processor),
            store,
            shared,
            options: &self.options,
            toolchain: self.toolchain,
            coverage: false,
            kept: None,
        };
        let mut lowered = driver.lower(&checked.program, &files, vec![(main, "run".to_owned())])?;
        change(&mut lowered.program);
        driver.compile(lowered)
    }

    fn store(&self) -> Store {
        Store::new(self.folder.clone())
    }

    /// Builds with the cache and says what was compiled, after a comparison with a build without it.
    fn compiled(&self) -> Vec<String> {
        let built = self.try_build(Some(&self.store())).expect("objects");
        assert!(built.damaged.is_empty() && built.unwritten.is_none());
        assert_eq!(built.objects, self.try_build(None).expect("objects").objects);
        built.timings.compiled().map(str::to_owned).collect()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn a_change_in_a_body_compiles_its_module() {
    let mut project = Project::new();
    assert_eq!(project.compiled(), ["total.ts", "names.ts", "main.ts", "@program"]);
    assert_eq!(project.compiled(), [""; 0]);
    project.change("total.ts", "i * 2", "i * 3");
    assert_eq!(project.compiled(), ["total.ts"]);
    project.change("total.ts", "i * 3", "i * 2");
    assert_eq!(project.compiled(), [""; 0], "the entry of the text before is still there");
}

#[test]
fn two_projects_share_the_modules_of_the_standard_library() {
    let list = |text: &str| {
        let mut project = Project::new();
        project.change("main.ts", "name(2) + total(3)", text);
        project
    };
    let (one, other) = (list("[1, 2].map((n) => n + 1).join()"), list("[3, 4].map((n) => n + 1).join(\"-\")"));
    let user = Project::new();
    let shared = [Shared { prefix: "rt:".to_owned(), store: user.store() }];
    let compiled = |project: &Project| -> Vec<String> {
        let built = project.build_with(Some(&project.store()), &shared).expect("objects");
        assert_eq!(built.objects, project.try_build(None).expect("objects").objects);
        built.timings.compiled().map(str::to_owned).collect()
    };
    let is_standard = |name: &String| name.starts_with("rt:");
    assert!(compiled(&one).iter().any(is_standard));
    let left = compiled(&other);
    assert!(left.iter().any(|name| name == "main.ts") && !left.iter().any(is_standard), "{left:?}");
}

#[test]
fn two_projects_share_the_modules_of_a_package() {
    let (one, mut other, user) = (Project::new(), Project::new(), Project::new());
    other.change("main.ts", "total(3)", "total(4)");
    // The module `total.ts` plays the one of the package.
    let shared = [Shared { prefix: "total".to_owned(), store: user.store() }];
    let compiled = |project: &Project| -> Vec<String> {
        let built = project.build_with(Some(&project.store()), &shared).expect("objects");
        assert_eq!(built.objects, project.try_build(None).expect("objects").objects);
        built.timings.compiled().map(str::to_owned).collect()
    };
    assert_eq!(compiled(&one), ["total.ts", "names.ts", "main.ts", "@program"]);
    assert_eq!(compiled(&other), ["names.ts", "main.ts", "@program"]);
}

#[test]
fn the_table_of_lines_is_the_last_object() {
    let built = Project::new().try_build(None).expect("objects");
    let names: Vec<&str> = built.objects.iter().map(|object| object.name.as_str()).collect();
    assert_eq!(names, ["total.ts", "names.ts", "main.ts", "@program", "@lines"]);
}

#[test]
fn a_change_in_an_inlined_body_compiles_the_modules_with_its_code() {
    let mut project = Project::new();
    project.change("total.ts", TOTAL, "export function total(n: number): number {\n  return n * 2;\n}\n");
    project.compiled();
    project.change("total.ts", "n * 2", "n * 3");
    assert_eq!(project.compiled(), ["main.ts"], "nothing else calls it, so its module has no copy");
}

#[test]
fn a_change_of_a_signature_compiles_the_importers_whose_code_changes() {
    let mut project = Project::new();
    project.compiled();
    project.change("total.ts", "export function total", "export const step = 2;\nexport function total");
    assert!(
        !project.compiled().contains(&"main.ts".to_owned()),
        "a new export changes nothing for who does not use it"
    );
    project.change("total.ts", "(n: number): number", "(n: number): string");
    project.change("total.ts", "return sum", "return `${sum}`");
    let compiled = project.compiled();
    assert!(compiled.contains(&"total.ts".to_owned()) && compiled.contains(&"main.ts".to_owned()), "{compiled:?}");
    assert!(!compiled.contains(&"names.ts".to_owned()), "{compiled:?}");
}

#[test]
fn what_the_rest_of_the_program_decides_is_part_of_the_key() {
    let mut project = Project::new();
    project.change("total.ts", TOTAL, &format!("{TOTAL}{}", TOTAL.replace("total", "other")));
    project.compiled();
    // Nobody called `other`, so the object of its module did not have it.
    project.change("main.ts", "import { total }", "import { other, total }");
    project.change("main.ts", "+ total(3)", "+ total(3) + other(4)");
    assert_eq!(project.compiled(), ["total.ts", "main.ts"]);
}

#[test]
fn a_question_about_a_type_that_no_object_has_is_part_of_the_key() {
    let project = Project::new();
    let build = |store: Option<&Store>, answer: &str| {
        let text = format!(
            "module \"main.ts\"\nfile \"main.ts\"\nfn @\"main.ts#asks\"(v0: ptr) -> i1 span(main.ts:1:1) {{\nblock0:\n    \
             v1 = {answer}\n    return v1\n}}\n"
        );
        let asks = parse(&text).expect("a module").functions.remove(0);
        let change = |program: &mut Program| {
            let main = program.modules.iter_mut().find(|module| module.name == "main.ts").expect("a main.ts");
            main.functions.push(asks);
        };
        project.build_changed(store, &[], change).expect("objects")
    };
    build(Some(&project.store()), "iconst.i1 0");
    for question in ["array_of v0, \"i1\"", "array_of v0, \"i64\""] {
        let made = build(Some(&project.store()), question);
        assert_eq!(made.timings.compiled().collect::<Vec<_>>(), ["main.ts", "@program"], "{question}");
        assert_eq!(made.objects, build(None, question).objects, "{question}");
    }
}

#[test]
fn another_option_or_another_toolchain_compiles_everything() {
    let mut project = Project::new();
    project.compiled();
    project.options.workers = NonZeroUsize::MIN;
    assert_eq!(project.compiled(), [""; 0], "the number of threads changes nothing");
    project.options.mode = BuildMode::Test;
    assert_eq!(project.compiled().len(), 4);
    project.options.target = Target::X64;
    assert_eq!(project.compiled().len(), 4);
    project.toolchain = "0.2.0";
    assert_eq!(project.compiled().len(), 4);
    project.processor = "another";
    assert_eq!(project.compiled().len(), 4, "a cache that comes from another machine");
}

#[test]
fn a_damaged_entry_is_compiled_again_and_told() {
    let project = Project::new();
    project.compiled();
    let kind = Kind::Object { backend: Cranelift.name(), target: Target::Arm64.name() };
    let folder = project.store().path(kind, &rtc_cache::Key([0; 32]));
    let mut entries: Vec<PathBuf> = std::fs::read_dir(folder.parent().expect("a folder"))
        .expect("the entries")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    entries.sort();
    assert_eq!(entries.len(), 4);
    std::fs::write(&entries[0], "something else").expect("written");
    let built = project.try_build(Some(&project.store())).expect("objects");
    assert_eq!(built.damaged, entries[..1]);
    assert_eq!(built.timings.compiled().count(), 1);
    assert_eq!(project.compiled(), [""; 0]);
}

#[test]
fn an_entry_of_another_form_is_compiled_again() {
    let project = Project::new();
    project.compiled();
    // Entries with a right checksum whose content is no object: another file of the cache cannot give one by itself.
    let kind = Kind::Object { backend: Cranelift.name(), target: Target::Arm64.name() };
    let path = project.store().path(kind, &rtc_cache::Key([0; 32]));
    let folder = path.parent().expect("a folder");
    for entry in std::fs::read_dir(folder).expect("the entries") {
        let path = entry.expect("an entry").path();
        let name = path.file_stem().expect("a name").to_string_lossy().into_owned();
        let bytes: Vec<u8> =
            (0..32).map(|at| u8::from_str_radix(&name[at * 2..at * 2 + 2], 16).expect("hex")).collect();
        let key = rtc_cache::Key(bytes.try_into().expect("32 bytes"));
        project.store().put(kind, &key, b"no object").expect("written");
    }
    let built = project.try_build(Some(&project.store())).expect("objects");
    assert_eq!((built.damaged.len(), built.timings.compiled().count()), (4, 4));
    assert_eq!(project.compiled(), [""; 0]);
}

#[test]
fn a_cache_that_cannot_be_written_only_warns() {
    let project = Project::new();
    std::fs::write(&project.folder, "a file").expect("written");
    let built = project.try_build(Some(&project.store())).expect("objects");
    assert!(built.unwritten.is_some());
    assert_eq!(built.objects.len(), 5);
    std::fs::remove_file(&project.folder).expect("removed");
}

#[test]
fn the_times_have_every_stage_and_every_module() {
    let project = Project::new();
    let timings = project.try_build(None).expect("objects").timings;
    let stages: Vec<String> = timings.stages.iter().map(|(stage, _)| stage.to_string()).collect();
    assert_eq!(stages, ["analysis", "lowering", "code"]);
    assert_eq!(timings.stages[2].0, Stage::Code);
    let modules: Vec<&str> = timings.modules.iter().map(|module| &*module.name).collect();
    assert_eq!(modules, ["total.ts", "names.ts", "main.ts", "@program"]);
}
