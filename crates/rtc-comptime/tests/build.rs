//! The calls of `comptime` of a build: which ones run together, with what, and which ones the cache
//! has. A function of the test takes the place of the worker.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use rtc_analysis::model::Node;
use rtc_cache::Store;
use rtc_comptime::build::{Build, Package, Ran, Refused, Why};
use rtc_comptime::wire::Request;
use rtc_comptime::worker::{Answer, Failure, Reason, Results};
use rtc_comptime::world::{Denied, Read};
use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::{Initializers, Module, Program};
use rtc_lower::Evaluated;

const HEAP: u64 = 1 << 20;
const TIME: Option<i64> = Some(5);
const FILE: &str = "data.txt";

fn module(text: &str) -> Module {
    parse(text).unwrap_or_else(|error| panic!("{error:?}"))
}

/// A function of the module `file` that gives `value`.
fn giving(file: &str, name: &str, value: &str) -> String {
    format!("\nfn @{file}#{name}() -> i32 span({file}:1:1) {{\nblock0:\n    {value}\n    return v0\n}}\n")
}

/// A module whose function `run` calls the one of its call of `comptime`, which calls `helper`.
fn calling(file: &str) -> Module {
    let functions = [
        giving(file, "run", &format!("v0 = call @{file}#@comptime()")),
        giving(file, "@comptime", &format!("v0 = call @{file}#helper()")),
        giving(file, "helper", "v0 = iconst.i32 1"),
    ];
    module(&format!("module \"{file}\"\nfile \"{file}\"\n{}", functions.concat()))
}

fn program() -> Program {
    let initializers = Initializers::Each(vec!["main.ts#run".to_owned(), "lib.ts#run".to_owned()]);
    Program { modules: vec![calling("main.ts"), calling("lib.ts")], initializers, ..Program::default() }
}

fn evaluated() -> Vec<Evaluated> {
    let call = |(file, name): (usize, &str)| Evaluated {
        node: Node { file, lo: 1, hi: 2 },
        function: format!("{name}#@comptime"),
        is_copied: false,
        is_schema: false,
        start: None,
    };
    [(0, "main.ts"), (1, "lib.ts")].map(call).to_vec()
}

/// A project with a package, in a folder of its own that the end of the test removes.
struct Project {
    folder: PathBuf,
    packages: Vec<Package>,
    /// The functions that were run, by the package of each request.
    asked: RefCell<Vec<(PathBuf, Vec<String>)>>,
}

impl Project {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("rtc-comptime-build-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join(FILE), "one").expect("a file");
        let package = |name: &str, file| Package {
            root: folder.join(name),
            patterns: vec![FILE.to_owned()],
            files: std::iter::once(file).collect(),
        };
        let packages = vec![package("lib", 1), package("", 0)];
        Self { folder, packages, asked: RefCell::default() }
    }

    /// What a worker gives whose functions read the file and give 7.
    fn results(&self, request: &Request) -> Results {
        let functions: Vec<String> = request.evaluations.iter().map(|one| one.function.clone()).collect();
        self.asked.borrow_mut().push((request.world.root.clone(), functions.clone()));
        assert_eq!((request.heap, request.world.time), (HEAP, TIME));
        let seven = |function: &String| {
            let (file, name) = function.split_once('#').expect("a module");
            module(&format!("module \"r\"\nfile \"{file}\"\n{}", giving(file, name, "v0 = iconst.i32 7")))
        };
        let bytes = fs::read(request.world.root.join(FILE)).ok();
        let hash = bytes.map(|bytes| rt_blake3::hash(&bytes));
        let reads = vec![Read { path: FILE.to_owned(), is_folder: false, hash }];
        Results { modules: functions.iter().map(seven).collect(), reads }
    }

    fn resolve(&self, program: &mut Program, run: &dyn Fn(&Request) -> Answer) -> Result<Vec<Ran>, Refused> {
        self.resolve_calls(program, &evaluated(), run)
    }

    fn resolve_calls(
        &self,
        program: &mut Program,
        evaluated: &[Evaluated],
        run: &dyn Fn(&Request) -> Answer,
    ) -> Result<Vec<Ran>, Refused> {
        let store = Store::new(self.folder.join("cache"));
        let build = Build {
            packages: &self.packages,
            store: Some(&store),
            toolchain: "1",
            heap: HEAP,
            time: TIME,
            locales: &[],
            run,
            schema: &|_, text| if text.is_empty() { Err("no schema".to_owned()) } else { Ok(format!("read {text}")) },
        };
        build.resolve(program, evaluated)
    }

    /// Builds the program and gives which packages the cache had.
    fn cached(&self) -> Vec<bool> {
        let ran = self.resolve(&mut program(), &|request| Ok(self.results(request))).expect("the results");
        ran.iter().map(|ran| ran.is_cached).collect()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn each_package_runs_its_calls_and_the_program_has_their_results() {
    let project = Project::new("results");
    let mut whole = program();
    let ran = project.resolve(&mut whole, &|request| Ok(project.results(request))).expect("the results");
    let expected = [("lib", "lib.ts"), ("", "main.ts")];
    let expected = expected.map(|(root, file)| (project.folder.join(root), vec![format!("{file}#@comptime")]));
    assert_eq!(*project.asked.borrow(), expected);
    let files: Vec<usize> = ran.iter().flat_map(|ran| &ran.calls).map(|call| call.file).collect();
    assert_eq!(files, [1, 0]);
    let text: String = whole.modules.iter().map(print).collect();
    assert_eq!(text.matches("iconst.i32 7").count(), 2, "{text}");
    assert!(!text.contains("helper") && !text.contains("@comptime"), "{text}");
}

/// A program whose call of `protobuf.schema` has the text of a file.
fn with_schema() -> (Program, Vec<Evaluated>) {
    let given = |name: &str, value: &str| {
        format!("\nfn @main.ts#{name}() -> str span(main.ts:1:1) {{\nblock0:\n    {value}\n    return v0\n}}\n")
    };
    let functions = given("run", "v0 = call @main.ts#@comptime()") + &given("@comptime", "v0 = strconst \"\"");
    let whole = module(&format!("module \"main.ts\"\nfile \"main.ts\"\n{functions}"));
    let initializers = Initializers::Each(vec!["main.ts#run".to_owned()]);
    let mut calls = evaluated();
    calls.truncate(1);
    calls[0].is_schema = true;
    (Program { modules: vec![whole], initializers, ..Program::default() }, calls)
}

fn text_result(text: &str) -> Results {
    let function = "fn @main.ts#@comptime() -> str span(main.ts:1:1) {\nblock0:\n    v0 = strconst";
    let result = module(&format!("module \"r\"\nfile \"main.ts\"\n\n{function} \"{text}\"\n    return v0\n}}\n"));
    Results { modules: vec![result], reads: Vec::new() }
}

#[test]
fn the_fields_of_a_schema_take_the_place_of_its_text_also_from_the_cache() {
    let project = Project::new("schema");
    for is_cached in [false, true] {
        let (mut whole, calls) = with_schema();
        let run = |_: &Request| Ok(text_result("file"));
        let ran = project.resolve_calls(&mut whole, &calls, &run).expect("the results");
        assert_eq!(ran[0].is_cached, is_cached);
        let text: String = whole.modules.iter().map(print).collect();
        assert!(text.contains("strconst \"read file\""), "{text}");
    }
}

#[test]
fn a_wrong_schema_stops_the_build_at_its_call() {
    let project = Project::new("wrong-schema");
    let (mut whole, calls) = with_schema();
    let refused = project.resolve_calls(&mut whole, &calls, &|_| Ok(text_result(""))).expect_err("a wrong schema");
    assert_eq!(refused, Refused { node: calls[0].node, why: Why::Schema("no schema".to_owned()) });
}

#[test]
fn the_cache_has_the_results_until_a_file_changes() {
    let project = Project::new("cache");
    assert_eq!(project.cached(), [false, false]);
    assert_eq!(project.cached(), [true, true]);
    assert_eq!(project.asked.borrow().len(), 2);
    fs::write(project.folder.join(FILE), "two").expect("a file");
    assert_eq!(project.cached(), [true, false]);
    // The file of the package was not there.
    fs::create_dir_all(project.folder.join("lib")).expect("a folder");
    fs::write(project.folder.join("lib").join(FILE), "new").expect("a file");
    assert_eq!(project.cached(), [false, true]);
}

#[test]
fn a_failure_is_of_its_call() {
    let project = Project::new("failures");
    let denied = Reason::Denied(Denied::Read("other.txt".to_owned()));
    for function in [Some("lib.ts#@comptime".to_owned()), None] {
        let run = |_: &Request| Err(Failure { function: function.clone(), reason: denied.clone() });
        let refused = project.resolve(&mut program(), &run).expect_err("a failure");
        assert_eq!((refused.node.file, refused.why), (1, Why::Failed(denied.clone())));
    }
    assert_eq!(project.cached(), [false, false], "a failure is not kept");
}

/// The functions of an answer take the place of those of the program with their names, so a worker gives only the ones
/// that it was asked for.
#[test]
fn an_answer_to_something_else_stops_the_build() {
    let project = Project::new("answers");
    let given = |name: &str| giving("main.ts", name, "v0 = iconst.i32 7");
    let answer = |functions: &[String]| module(&format!("module \"r\"\nfile \"main.ts\"\n{}", functions.concat()));
    let read = |path: &str, is_folder| Read { path: path.to_owned(), is_folder, hash: None };
    let right = answer(&[given("@comptime")]);
    let calls = &evaluated()[..1];
    for (modules, reads) in [
        (vec![answer(&[given("run")])], vec![]),
        (vec![answer(&[given("@comptime"), given("run")])], vec![]),
        (vec![right.clone(), answer(&[given("run")])], vec![]),
        (vec![answer(&[])], vec![]),
        (vec![], vec![]),
        (vec![right.clone()], vec![read("/etc/passwd", false)]),
        (vec![right.clone()], vec![read("other", true)]),
    ] {
        let results = Results { modules, reads };
        let run = |_: &Request| Ok(results.clone());
        let refused = project.resolve_calls(&mut program(), calls, &run).expect_err("another answer");
        assert!(matches!(refused.why, Why::Failed(Reason::Broken(_))), "{refused:?}");
    }
    let run = |_: &Request| Ok(Results { modules: vec![right.clone()], reads: vec![read(FILE, false)] });
    assert!(project.resolve_calls(&mut program(), calls, &run).is_ok());
}

#[test]
fn a_binding_without_a_value_is_told_at_its_call() {
    let project = Project::new("unknown");
    let text = "module \"main.ts\"\nfile \"main.ts\"\nglobal 0 @main.ts#port: i32\n";
    let functions = [
        giving("main.ts", "run", "v0 = call @main.ts#@comptime()"),
        giving("main.ts", "@comptime", "v0 = load_global 0"),
    ];
    let mut whole = program();
    whole.modules[0] = module(&format!("{text}{}", functions.concat()));
    let refused = project.resolve(&mut whole, &|request| Ok(project.results(request))).expect_err("an unknown value");
    assert_eq!((refused.node.file, refused.why), (0, Why::Unknown("port".to_owned())));
}

/// What the call gives would depend on what the program did before.
#[test]
fn a_binding_that_changes_has_no_value_for_a_call() {
    let project = Project::new("changing");
    let text = "module \"main.ts\"\nfile \"main.ts\"\nglobal 0 @main.ts#port: i32\n";
    let prepare = "\nfn @main.ts#@prepare-changing() -> void span(main.ts:1:1) {\nblock0:\n    v0 = iconst.i32 1\n    \
                   store_global 0, v0\n    return\n}\n";
    let functions = [
        giving("main.ts", "run", "v0 = call @main.ts#@comptime()"),
        giving("main.ts", "@comptime", "v0 = call @main.ts#helper()"),
        giving("main.ts", "helper", "v0 = load_global 0"),
        prepare.to_owned(),
    ];
    let mut whole = program();
    whole.modules[0] = module(&format!("{text}{}", functions.concat()));
    let refused = project.resolve(&mut whole, &|request| Ok(project.results(request))).expect_err("an unknown value");
    assert_eq!((refused.node.file, refused.why), (0, Why::Unknown("port".to_owned())));
}

#[test]
fn a_program_without_a_cache_runs_its_calls() {
    let project = Project::new("none");
    let run = |request: &Request| Ok(project.results(request));
    let build = Build {
        packages: &project.packages,
        store: None,
        toolchain: "1",
        heap: HEAP,
        time: TIME,
        locales: &[],
        schema: &|_, _| unreachable!("no call has a schema"),
        run: &run,
    };
    let ran = build.resolve(&mut program(), &evaluated()).expect("the results");
    assert!(ran.iter().all(|ran| !ran.is_cached));
    assert_eq!(ran[1].root, Path::new(&project.folder).join(""));
}
