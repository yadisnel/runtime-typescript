//! The program that has the tests or the benchmarks of a project: `rt test` writes a module that says
//! which file begins before each of theirs, and compiles them all to one executable, as it does with a script.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rt_doc::examples::{Examples, examples, library_import};
use rt_doc::package::{ModuleDoc, Package};
use rt_json_core::{Value, to_string};
use rt_project::analysis::source_files;
use rt_project::disk::Disk;
use rt_project::hosted::hosted;
use rt_project::pool::Threads;
use rt_project::project::{Project, ProjectError};
use rtc_codegen_common::backend::BuildMode;
use rtc_resolve::entries::EntryKind;

use crate::args::Invocation;
use crate::build::Settings;
use crate::cmd::build::settings;
use crate::cmd::check::{paths, without_project};
use crate::cmd::run::executable_of;
use crate::commands::{Output, exit};

/// What ends the name of a file of benchmarks.
const BENCHES: [&str; 2] = [".bench.ts", ".bench.tsx"];
/// The module that runs the files.
const MAIN: &str = "main.ts";
/// The module that gives the application of the project to `testServer`, and what names it in a test.
const APPLICATION: &str = "application.tsx";
const SERVER: &str = "testServer";
/// What a test names to have a database, and the module that opens each kind.
const DATABASES: [(&str, &str); 2] = [("memory", "rt:test/database"), ("docker", "rt:test/database_server")];

/// The folder, in that of the program, of the one that counts what runs, and its list of places.
const COVERED: &str = "covered";
const PLACES: &str = "places.txt";

/// What a program runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The tests: `tests/**` and the `*.test.ts` of `src/`.
    Tests,
    /// The benchmarks: the `*.bench.ts` of the project.
    Benches,
    /// The examples of the documentation, by the modules that have them.
    Examples,
}

impl Kind {
    /// The folder of the program, in that of the project.
    fn folder(self) -> &'static str {
        match self {
            Self::Tests => ".rt/test",
            Self::Benches => ".rt/bench/program",
            Self::Examples => ".rt/doc/program",
        }
    }

    /// The function of `rt:test/runner` that runs them.
    fn main(self) -> &'static str {
        match self {
            Self::Tests | Self::Examples => "main",
            Self::Benches => "mainBench",
        }
    }

    /// What the process has whatever the manifest says. Each one has a core, as the modules of a program run in every
    /// core of it, and only that of the benchmarks stays on one: those of the tests run at once.
    fn runtime(self) -> &'static str {
        match self {
            Self::Tests | Self::Examples => "server.cores=1\nserver.pin=false\ntest.seeded=true\n",
            Self::Benches => "server.cores=1\nserver.pin=true\n",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Tests => "tests",
            Self::Benches => "benchmarks",
            Self::Examples => "examples",
        }
    }
}

/// An executable with the files that it can run.
#[derive(Clone, Debug)]
pub struct Program {
    /// Where it is.
    pub executable: PathBuf,
    /// The files, by their paths in the project.
    pub files: Vec<String>,
    /// The list of the places that it counts, when it does.
    pub places: Option<PathBuf>,
}

/// Builds the program of the files that the command names; what the compiler warns of goes with it.
///
/// # Errors
///
/// What the command prints when there is no program.
pub fn program(invocation: &Invocation, project: &Project, kind: Kind) -> Result<(Program, Output), Output> {
    let examples = if kind == Kind::Examples { examples_of(project) } else { Vec::new() };
    let files = files(project, &paths(invocation), (kind, &examples)).map_err(|error| match error {
        ProjectError::Missing(message) => Output::error(&message, exit::USAGE),
        wrong @ ProjectError::Wrong(..) => without_project(invocation, wrong),
    })?;
    if files.is_empty() {
        return Err(Output::error(&format!("there are no {} here", kind.name()), exit::FAILURE));
    }
    let folder = project.folder.join(kind.folder());
    let failed = |error: io::Error| {
        Output::error(&format!("cannot write in `{}`: {error}", folder.display()), exit::ENVIRONMENT)
    };
    let application = application(invocation, project, kind).map_err(|error| without_project(invocation, error))?;
    let modules =
        if kind == Kind::Examples { of_examples(&files, &examples) } else { modules(&files, kind, application) };
    write(&folder, &modules).map_err(failed)?;
    let mut settings = Settings { out: folder.clone(), runtime: kind.runtime(), ..settings(invocation, project) };
    if kind == Kind::Benches || invocation.has("--release") {
        settings.code.mode = BuildMode::Release;
    }
    if invocation.has("--coverage") {
        // It is another program, which has a folder of its own beside that of the one that counts nothing.
        settings.out = folder.join(COVERED);
        fs::create_dir_all(&settings.out).map_err(failed)?;
        settings.places = Some(settings.out.join(PLACES));
    }
    let places = settings.places.clone();
    let (executable, said) = executable_of(invocation, &project.alone(), &folder.join(MAIN), settings)?;
    Ok((Program { executable, files, places }, said))
}

/// The folder of the program that calls a route, in that of the project.
const ROUTE_FOLDER: &str = ".rt/mcp/program";

/// Builds the program that sends the request of its first argument to the application of the project.
///
/// # Errors
///
/// What the command prints when there is no program.
pub fn route_program(invocation: &Invocation, project: &Project) -> Result<PathBuf, Output> {
    let back = "../".repeat(ROUTE_FOLDER.split('/').count());
    let threads = Threads::of(invocation.value("--jobs"));
    let text = hosted(project, &back, threads, &Disk).map_err(|error| without_project(invocation, error))?;
    let text = text.ok_or_else(|| Output::error("the project has no routes and no application", exit::FAILURE))?;
    let folder = project.folder.join(ROUTE_FOLDER);
    write(&folder, &route_modules(text)).map_err(|error| {
        Output::error(&format!("cannot write in `{}`: {error}", folder.display()), exit::ENVIRONMENT)
    })?;
    let runtime = Kind::Tests.runtime();
    let settings = Settings { out: folder.clone(), runtime, ..settings(invocation, project) };
    executable_of(invocation, &project.alone(), &folder.join(MAIN), settings).map(|(executable, _)| executable)
}

/// The modules of the program that calls a route, with the `application` of the project.
fn route_modules(application: String) -> [(String, String); 2] {
    let main = format!("import \"./{APPLICATION}\";\nimport {{ main }} from \"rt:test/route\";\n\nawait main();\n");
    [(APPLICATION.to_owned(), application), (MAIN.to_owned(), main)]
}

/// The module of the application, when a test of the project opens it.
fn application(invocation: &Invocation, project: &Project, kind: Kind) -> Result<Option<String>, ProjectError> {
    if kind != Kind::Tests {
        return Ok(None);
    }
    // A file that nobody asked for may have the function that opens the server for the others.
    let all = files(project, &[], (kind, &[]))?;
    // The compiler says that a file cannot be read.
    let texts = all.iter().filter_map(|path| fs::read_to_string(project.folder.join(path)).ok());
    let texts: Vec<String> = texts.filter(|text| text.contains(SERVER)).collect();
    if texts.is_empty() {
        return Ok(None);
    }
    let names = |name: &str| texts.iter().any(|text| text.contains(&format!("\"{name}\"")));
    let opened = DATABASES.into_iter().filter(|(name, _)| names(name));
    let databases = opened.fold(String::new(), |mut lines, (_, module)| {
        let _ = writeln!(lines, "import {module:?};");
        lines
    });
    let threads = Threads::of(invocation.value("--jobs"));
    let text = hosted(project, &up(kind), threads, &Disk)?;
    Ok(text.map(|text| databases + &text))
}

/// The files of `kind` at `paths`, or all of them, sorted.
fn files(
    project: &Project,
    paths: &[PathBuf],
    (kind, examples): (Kind, &[Examples]),
) -> Result<Vec<String>, ProjectError> {
    let is_bench = |path: &String| BENCHES.iter().any(|end| path.ends_with(end));
    let mut all: Vec<String> = Vec::new();
    match kind {
        Kind::Tests => {
            let entries = project.entries(&Disk, &project.context()?).entries;
            let tests = entries.into_iter().filter(|entry| entry.kind == EntryKind::Test).map(|entry| entry.path);
            all.extend(tests.filter(|path| !is_bench(path)));
        }
        Kind::Examples => all.extend(examples.iter().map(|module| module.path.clone())),
        Kind::Benches => {
            source_files(&project.folder, Path::new(""), &mut all);
            all.retain(is_bench);
        }
    }
    all.sort();
    if paths.is_empty() {
        return Ok(all);
    }
    let mut asked = Vec::new();
    for path in paths {
        let missing = |why: &str| ProjectError::Missing(format!("cannot run `{}`: {why}", path.display()));
        let real = path.canonicalize().map_err(|error| missing(&error.to_string()))?;
        let inside = real.strip_prefix(&project.folder).map_err(|_| missing("it is outside the project"))?;
        let found: Vec<&String> = all.iter().filter(|file| Path::new(file).starts_with(inside)).collect();
        if found.is_empty() {
            return Err(missing(&format!("it has no {}", kind.name())));
        }
        asked.extend(found.into_iter().cloned());
    }
    asked.sort();
    asked.dedup();
    Ok(asked)
}

/// The examples of the documentation of a project. Each program imports the modules by their files, and those of the
/// standard library by their names.
fn examples_of(project: &Project) -> Vec<Examples> {
    let back = up(Kind::Examples);
    let is_library = project.is_library();
    let import_of = |module: &ModuleDoc| {
        if is_library { library_import(&project.folder, module) } else { Some(format!("{back}{}", module.path)) }
    };
    examples(&Package::of(project, false), &import_of)
}

/// The way from the folder of a program to that of the project.
fn up(kind: Kind) -> String {
    "../".repeat(kind.folder().split('/').count())
}

fn text(text: &str) -> String {
    to_string(&Value::from(text)).unwrap_or_default()
}

/// The module that says that a file begins.
fn beginning(at: usize, path: &str) -> (String, String) {
    let code = format!("import {{ file }} from \"rt:test/runner\";\n\nfile({});\n", text(path));
    (format!("file{at}.ts"), code)
}

/// The modules of the program of the examples: those of a module go behind the one that says that it begins.
fn of_examples(files: &[String], examples: &[Examples]) -> Vec<(String, String)> {
    let mut main = "import { main } from \"rt:test/runner\";\n".to_owned();
    let mut modules = Vec::new();
    for (at, module) in examples.iter().filter(|module| files.contains(&module.path)).enumerate() {
        modules.push(beginning(at, &module.path));
        let _ = writeln!(main, "import \"./file{at}.ts\";");
        for (number, program) in module.programs.iter().enumerate() {
            let folder = format!("example{at}_{number}");
            let beside = program.beside.iter().map(|(path, code)| (format!("{folder}/{path}"), code.clone()));
            modules.extend(beside);
            let alone = || format!("{folder}.{}", program.extension);
            let name = program.path.as_ref().map_or_else(alone, |path| format!("{folder}/{path}"));
            let _ = writeln!(main, "import \"./{name}\";");
            modules.push((name, program.code.clone()));
        }
    }
    main.push_str("\nawait main();\n");
    modules.push((MAIN.to_owned(), main));
    modules
}

/// The modules of the program, by their names. The import of each file goes behind that of a module that says that the
/// file begins, since the imports of a module run in their order. That of the application goes before all of them.
fn modules(files: &[String], kind: Kind, application: Option<String>) -> Vec<(String, String)> {
    let back = up(kind);
    let begins = files.iter().enumerate().map(|(at, path)| beginning(at, path));
    let main = kind.main();
    let mut code = format!("import {{ {main} }} from \"rt:test/runner\";\n");
    if application.is_some() {
        let _ = writeln!(code, "import \"./{APPLICATION}\";");
    }
    for (at, path) in files.iter().enumerate() {
        let _ = writeln!(code, "import \"./file{at}.ts\";\nimport {};", text(&format!("{back}{path}")));
    }
    let _ = writeln!(code, "\nawait {main}();");
    let application = application.map(|text| (APPLICATION.to_owned(), text));
    begins.chain(application).chain([(MAIN.to_owned(), code)]).collect()
}

/// Writes the modules that have changed, so that the executable of the others is still that of the last time.
fn write(folder: &Path, modules: &[(String, String)]) -> io::Result<()> {
    for (name, code) in modules {
        let path = folder.join(name);
        fs::create_dir_all(path.parent().unwrap_or(folder))?;
        if fs::read(&path).ok().as_deref() != Some(code.as_bytes()) {
            fs::write(path, code)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Kind, modules, of_examples, route_modules};
    use rt_doc::examples::{Examples, Program};

    #[test]
    fn the_examples_of_a_module_go_behind_its_name() {
        let one = |path: &str, extensions: &[&'static str]| {
            let program = |extension| Program { code: "f();".to_owned(), extension, path: None, beside: Vec::new() };
            let programs = extensions.iter().map(|extension| program(extension));
            Examples { path: path.to_owned(), programs: programs.collect() }
        };
        let examples = [one("src/a.ts", &["ts"]), one("src/b.ts", &["ts", "tsx"])];
        let modules = of_examples(&["src/b.ts".to_owned()], &examples);
        let names: Vec<&str> = modules.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["file0.ts", "example0_0.ts", "example0_1.tsx", "main.ts"]);
        let main = "import { main } from \"rt:test/runner\";\nimport \"./file0.ts\";\nimport \"./example0_0.ts\";\n\
                    import \"./example0_1.tsx\";\n\nawait main();\n";
        assert_eq!(modules[3].1, main);
    }

    #[test]
    fn an_example_of_several_files_has_a_folder() {
        let beside = vec![("src/a.server.ts".to_owned(), "a();".to_owned())];
        let path = Some("src/use.tsx".to_owned());
        let programs = vec![Program { code: "f();".to_owned(), extension: "tsx", path, beside }];
        let modules = of_examples(&["src/b.ts".to_owned()], &[Examples { path: "src/b.ts".to_owned(), programs }]);
        let names: Vec<&str> = modules.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["file0.ts", "example0_0/src/a.server.ts", "example0_0/src/use.tsx", "main.ts"]);
        assert!(modules[3].1.contains("import \"./example0_0/src/use.tsx\";\n"), "{}", modules[3].1);
        assert!(!modules[3].1.contains("a.server.ts"), "{}", modules[3].1);
    }

    #[test]
    fn each_file_is_named_before_it_is_imported() {
        let files = ["src/a.test.ts".to_owned(), "tests/b.ts".to_owned()];
        let modules = modules(&files, Kind::Tests, None);
        let names: Vec<&str> = modules.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["file0.ts", "file1.ts", "main.ts"]);
        assert_eq!(modules[1].1, "import { file } from \"rt:test/runner\";\n\nfile(\"tests/b.ts\");\n");
        let main = "import { main } from \"rt:test/runner\";\nimport \"./file0.ts\";\nimport \"../../src/a.test.ts\";\n\
                    import \"./file1.ts\";\nimport \"../../tests/b.ts\";\n\nawait main();\n";
        assert_eq!(modules[2].1, main);
    }

    #[test]
    fn the_application_goes_before_the_tests() {
        let modules = modules(&["tests/a.ts".to_owned()], Kind::Tests, Some("host();\n".to_owned()));
        assert_eq!(modules[1], ("application.tsx".to_owned(), "host();\n".to_owned()));
        let main = "import { main } from \"rt:test/runner\";\nimport \"./application.tsx\";\nimport \"./file0.ts\";\n\
                    import \"../../tests/a.ts\";\n\nawait main();\n";
        assert_eq!(modules[2].1, main);
    }

    #[test]
    fn the_program_of_a_route_has_the_application_that_it_imports() {
        let [(application, _), (_, main)] = route_modules("host();\n".to_owned());
        assert!(main.starts_with(&format!("import \"./{application}\";\n")), "{main}");
    }

    #[test]
    fn the_benchmarks_have_a_program_of_their_own() {
        let modules = modules(&["benches/a.bench.ts".to_owned()], Kind::Benches, None);
        assert!(
            modules[1].1.contains("import \"../../../benches/a.bench.ts\";") && modules[1].1.contains("mainBench()")
        );
    }
}
