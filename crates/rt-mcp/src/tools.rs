//! The tools of the server (`contracts/api-lsp.md`), each with what it takes, what it gives and what it does.

use std::path::{Path, PathBuf};

use rt_json_core::{Object, Value};
use rt_lsp::exports::exported;
use rt_lsp::handlers::difference;
use rt_lsp::message::object;
use rt_lsp::names::{Index, Units};
use rt_lsp::types::type_at;
use rt_project::analysis::{analyse, is_typescript};
use rt_project::disk::Disk;
use rt_project::fix::Check;
use rt_project::linted::alone;
use rt_project::pool::Threads;
use rt_project::project::{Project, ProjectError};
use rtc_diag::examples::{Example, examples};
use rtc_diag::source_map::{LineIndex, Position};
use rtc_diag::{Code, Report, Source, equivalents, explain, json};
use rtc_resolve::entries::{EntryKind, text_of};
use rtc_syntax::ext::{ModuleKind, classify};
use rtc_syntax::parse::parse_file;

use crate::project::{Asked, Host, why};
use crate::shape::{Field, Shape};
use crate::{docs, functions};

/// What a call of a tool changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Nothing.
    Reads,
    /// Nothing, and it asks another machine.
    Asks,
    /// It writes files of its own.
    Makes,
    /// It writes over the files of the project.
    Rewrites,
    /// It runs the code of the project, which may do anything.
    Runs,
}

/// A tool.
#[derive(Debug)]
pub struct Tool {
    /// Its name.
    pub name: &'static str,
    title: &'static str,
    description: &'static str,
    /// What it takes.
    pub input: Shape,
    /// What it gives.
    pub output: Shape,
    /// What it changes.
    pub effect: Effect,
    /// What it does with arguments that have the form of `input`; else, why it cannot.
    pub run: fn(&Host, &Object) -> Result<Value, String>,
}

const TEXTS: Shape = Shape::List(&Shape::Text);

const POSITION: Shape = Shape::Record(&[
    Field::needed("line", Shape::Whole(1), "The line, from 1."),
    Field::needed("column", Shape::Whole(1), "The column in UTF-16 units, from 1."),
    Field::needed("offset", Shape::Whole(0), "The byte, from 0."),
]);

const EDIT: Shape = Shape::Record(&[
    Field::needed("file", Shape::Text, "The file."),
    Field::needed("start", Shape::Whole(0), "The first byte that changes."),
    Field::needed("end", Shape::Whole(0), "The byte after the last."),
    Field::needed("text", Shape::Text, "The new text."),
]);

const LABEL: Shape = Shape::Record(&[
    Field::needed(
        "span",
        Shape::Record(&[
            Field::needed("start", Shape::Whole(0), "The first byte."),
            Field::needed("end", Shape::Whole(0), "The byte after the last."),
        ]),
        "The bytes it is about.",
    ),
    Field::optional("file", Shape::Text, "Their file, when it is not that of the diagnostic."),
    Field::needed("text", Shape::Text, "What it says of them."),
]);

const DIAGNOSTIC: Shape = Shape::Record(&[
    Field::optional("code", Shape::Text, "Its code, which `rt_explain` explains."),
    Field::needed("severity", Shape::Text, "`error`, `warning` or `note`."),
    Field::needed("message", Shape::Text, "What is wrong."),
    Field::optional("file", Shape::Text, "The file."),
    Field::optional("start", POSITION, "Where it starts."),
    Field::optional("end", POSITION, "Where it ends."),
    Field::optional("labels", Shape::List(&LABEL), "What it says of each place."),
    Field::optional("help", Shape::Text, "What to do."),
    Field::optional("edits", Shape::List(&EDIT), "The rewrite that corrects it, which `rt_fix` makes."),
    Field::optional("notes", TEXTS, "More about it."),
    Field::optional("hidden", Shape::Whole(1), "How many diagnostics of the file are not in the list."),
]);

const DIAGNOSTICS: Field = Field::needed("diagnostics", Shape::List(&DIAGNOSTIC), "What was found.");

const SYMBOL: Shape = Shape::Record(&[
    Field::needed("module", Shape::Text, "What an import writes, the path of a file, or `global`."),
    Field::needed("name", Shape::Text, "Its name."),
    Field::needed("signature", Shape::Text, "Its declaration, without its body."),
    Field::needed("doc", Shape::Text, "Its documentation; empty when it has none."),
    Field::optional("example", Shape::Text, "An example."),
]);

const EQUIVALENT: Shape = Shape::Record(&[
    Field::needed("from", TEXTS, "The names of the API; a `*` is any name."),
    Field::needed("framework", Shape::Text, "The framework it is from."),
    Field::needed("rt", Shape::Text, "What rt has for it."),
    Field::needed("example", Shape::Text, "A module that uses it."),
    Field::needed("notes", Shape::Text, "What to know about it."),
]);

const FAILURE: Shape = Shape::Record(&[
    Field::needed("name", Shape::Text, "The name of the test, with those of its suites."),
    Field::needed("file", Shape::Text, "Its file."),
    Field::needed("message", Shape::Text, "Why it fails."),
    Field::optional("diff", Shape::Text, "What was expected against what was given."),
]);

const ROUTE: Shape = Shape::Record(&[
    Field::needed("pattern", Shape::Text, "Its path, as `/users/:id`."),
    Field::needed("methods", TEXTS, "The methods it answers."),
    Field::needed("file", Shape::Text, "The file that serves it."),
    Field::needed("kind", Shape::Text, "`page`, `endpoint` or `file`, one made by a function such as `robots.txt`."),
    Field::optional("host", Shape::Text, "The host whose requests it is for; none for those of any host."),
]);

const FUNCTION: Shape = Shape::Record(&[
    Field::needed("name", Shape::Text, "The name that its file exports."),
    Field::needed("kind", Shape::Text, "`query`, `action`, `stream` or `form`."),
    Field::needed("file", Shape::Text, "Its file."),
    Field::needed("input", Shape::Text, "The type of its input."),
    Field::needed("output", Shape::Text, "The type of its output, or of each value of a stream."),
]);

const PACKAGE: Shape = Shape::Record(&[
    Field::needed("name", Shape::Text, "Its name, which `rt add` takes."),
    Field::needed("version", Shape::Text, "Its last version."),
    Field::needed("description", Shape::Text, "What its author says of it."),
]);

/// Every tool, in the order of the contract.
pub const TOOLS: &[Tool] = &[
    Tool {
        name: "rt_check",
        title: "Check the project",
        description: "Finds the errors of an rt project without building it. Call it after each change.",
        input: Shape::Record(&[Field::optional("paths", TEXTS, "Files or folders of the project; without them, all.")]),
        output: Shape::Record(&[DIAGNOSTICS]),
        effect: Effect::Reads,
        run: check,
    },
    Tool {
        name: "rt_fix",
        title: "Make the rewrites",
        description: "Writes in the files the rewrites that the diagnostics propose, except those that give new errors.",
        input: Shape::Record(&[
            Field::optional("codes", TEXTS, "Only the rewrites of these codes, as `strict::var`."),
            Field::optional("paths", TEXTS, "Files or folders of the project; without them, all."),
        ]),
        output: Shape::Record(&[
            Field::needed("edits", Shape::List(&EDIT), "What changed, one for each file."),
            Field::needed("applied", Shape::Flag, "Whether a file changed."),
        ]),
        effect: Effect::Rewrites,
        run: fix,
    },
    Tool {
        name: "rt_explain",
        title: "Explain a code",
        description: "Explains a diagnostic code, with code that has the error and code that does not.",
        input: Shape::Record(&[Field::needed("code", Shape::Text, "The code, as `strict::any`.")]),
        output: Shape::Record(&[
            Field::needed("text", Shape::Text, "The page of the code."),
            Field::needed("wrong", Shape::Text, "Code that has the error."),
            Field::needed("right", Shape::Text, "The same without it."),
        ]),
        effect: Effect::Reads,
        run: explanation,
    },
    Tool {
        name: "rt_docs",
        title: "Search the documentation",
        description: "Searches the standard library of this version of rt and what the project exports.",
        input: Shape::Record(&[
            Field::needed("query", Shape::Text, "A name, or words of the documentation. Empty, everything."),
            Field::optional("module", Shape::Text, "Only this one: `rt:http`, `src/lib/total.ts` or `global`."),
        ]),
        output: Shape::Record(&[Field::needed("symbols", Shape::List(&SYMBOL), "What was found, the nearest first.")]),
        effect: Effect::Reads,
        run: documentation,
    },
    Tool {
        name: "rt_equivalent",
        title: "Find what rt has for an API",
        description: "Tells what to use in rt for an API of another framework, as `useState` or `express.Router`.",
        input: Shape::Record(&[Field::needed("from", Shape::Text, "The API, as `prisma.user.findMany`.")]),
        output: Shape::Record(&[Field::needed(
            "equivalents",
            Shape::List(&EQUIVALENT),
            "One for each framework that has an API of that name.",
        )]),
        effect: Effect::Reads,
        run: equivalent,
    },
    Tool {
        name: "rt_type_at",
        title: "Tell the type of a value",
        description: "Tells the type of the value at a position of a file, and its name.",
        input: Shape::Record(&[
            Field::needed("file", Shape::Text, "The file, from the folder of the project."),
            Field::needed("line", Shape::Whole(1), "The line, from 1."),
            Field::needed("column", Shape::Whole(1), "The column in UTF-16 units, from 1."),
        ]),
        output: Shape::Record(&[
            Field::needed("type", Shape::Text, "The type, after narrowing."),
            Field::optional("symbol", Shape::Text, "The name there."),
        ]),
        effect: Effect::Reads,
        run: typed,
    },
    Tool {
        name: "rt_routes",
        title: "List the routes",
        description: "Lists the routes of the project, with their methods and their files.",
        input: Shape::Record(&[]),
        output: Shape::Record(&[Field::needed("routes", Shape::List(&ROUTE), "In the order they are tried.")]),
        effect: Effect::Reads,
        run: routes,
    },
    Tool {
        name: "rt_server_functions",
        title: "List the server functions",
        description: "Lists the queries, the actions and the streams that the `*.server.ts` files export.",
        input: Shape::Record(&[]),
        output: Shape::Record(&[Field::needed("functions", Shape::List(&FUNCTION), "By file and by name.")]),
        effect: Effect::Reads,
        run: functions::listed,
    },
    Tool {
        name: "rt_test",
        title: "Run the tests",
        description: "Compiles the tests of the project and runs them.",
        input: Shape::Record(&[
            Field::optional("filter", Shape::Text, "Only the tests whose name this regular expression finds."),
            Field::optional("paths", TEXTS, "Files or folders of tests; without them, all."),
        ]),
        output: Shape::Record(&[
            Field::needed("passed", Shape::Whole(0), "How many tests passed."),
            Field::needed("failed", Shape::List(&FAILURE), "Those that fail."),
        ]),
        effect: Effect::Runs,
        run: test,
    },
    Tool {
        name: "rt_build",
        title: "Build the executable",
        description: "Builds the executable of the project in `dist/`.",
        input: Shape::Record(&[Field::optional(
            "release",
            Shape::Flag,
            "Whether it is the program that is published, which takes longer to build. By default, `false`.",
        )]),
        output: Shape::Record(&[
            Field::needed("ok", Shape::Flag, "Whether there is an executable."),
            DIAGNOSTICS,
            Field::optional("output", Shape::Text, "Its path and its size, or why there is none."),
        ]),
        effect: Effect::Makes,
        run: build,
    },
    Tool {
        name: "rt_run_route",
        title: "Call a route",
        description: "Sends a request to the application of the project in the test server, without a socket.",
        input: Shape::Record(&[
            Field::needed("method", Shape::Text, "The method, as `GET`."),
            Field::needed("path", Shape::Text, "The path with its query, or a whole URL for the routes of a host."),
            Field::optional("body", Shape::Text, "The body. One in JSON needs its `content-type` in `headers`."),
            Field::optional("headers", Shape::Texts, "The headers, by their names."),
        ]),
        output: Shape::Record(&[
            Field::needed("status", Shape::Whole(100), "The status of the answer."),
            Field::needed("headers", Shape::Texts, "Its headers, by their names in lower case."),
            Field::needed("body", Shape::Text, "Its body as text."),
        ]),
        effect: Effect::Runs,
        run: functions::run_route,
    },
    Tool {
        name: "rt_registry_search",
        title: "Search the packages",
        description: "Searches the registry of the project. The authors of the packages write their descriptions.",
        input: Shape::Record(&[Field::needed(
            "query",
            Shape::Text,
            "A name, or words of the descriptions. Empty, the last packages that were published.",
        )]),
        output: Shape::Record(&[Field::needed("packages", Shape::List(&PACKAGE), "The ones that fit best, first.")]),
        effect: Effect::Asks,
        run: |host, arguments| (host.search)(text(arguments, "query").unwrap_or_default()),
    },
];

impl Tool {
    /// What the client knows of it.
    #[must_use]
    pub fn listed(&self) -> Value {
        let annotations = object([
            ("title", self.title.into()),
            ("readOnlyHint", matches!(self.effect, Effect::Reads | Effect::Asks).into()),
            ("destructiveHint", matches!(self.effect, Effect::Rewrites | Effect::Runs).into()),
            ("idempotentHint", (self.effect != Effect::Runs).into()),
            ("openWorldHint", matches!(self.effect, Effect::Runs | Effect::Asks).into()),
        ]);
        object([
            ("name", self.name.into()),
            ("title", self.title.into()),
            ("description", self.description.into()),
            ("inputSchema", self.input.schema()),
            ("outputSchema", self.output.schema()),
            ("annotations", annotations),
        ])
    }
}

/// The text of an argument.
fn text<'a>(arguments: &'a Object, name: &str) -> Option<&'a str> {
    arguments.get(name)?.as_str()
}

/// The texts of an argument; none when it is not given.
fn texts(arguments: &Object, name: &str) -> Vec<String> {
    let all = arguments.get(name).and_then(Value::as_array).unwrap_or_default();
    all.iter().filter_map(Value::as_str).map(str::to_owned).collect()
}

/// The paths of the arguments, which are written from the folder of the project.
fn paths(project: &Project, arguments: &Object) -> Vec<PathBuf> {
    texts(arguments, "paths").iter().map(|path| project.folder.join(path)).collect()
}

fn diagnostics(report: &Report, sources: &[Source]) -> Value {
    object([("diagnostics", Value::Array(json::objects(report, sources)))])
}

/// `rt_check`. A wrong manifest is one more thing that is found.
pub(crate) fn check(host: &Host, arguments: &Object) -> Result<Value, String> {
    let checked = host.project().and_then(|project| {
        let analysis = analyse(&project, &paths(&project, arguments), Threads::of(None), &Disk)?;
        Ok(diagnostics(&Report::new(analysis.found), &analysis.sources))
    });
    match checked {
        Err(ProjectError::Wrong(report, sources)) => Ok(diagnostics(&report, &sources)),
        other => other.map_err(|error| why(&error)),
    }
}

fn fix(host: &Host, arguments: &Object) -> Result<Value, String> {
    let codes = texts(arguments, "codes");
    if let Some(code) = codes.iter().find(|code| Code::from_name(code).is_none()) {
        return Err(explain::unknown(code));
    }
    let project = host.project().map_err(|error| why(&error))?;
    let paths = paths(&project, arguments);
    let check = Check::new(project, paths, Threads::of(None)).of_codes(codes);
    let fixed = check.fixed().map_err(|error| why(&error))?;
    let mut edits = Vec::new();
    for (path, after) in &fixed.files.0 {
        let before = std::fs::read(path).map_err(|error| format!("cannot read `{path}`: {error}"))?;
        let (before, after) = (String::from_utf8_lossy(&before), String::from_utf8_lossy(after));
        // Offsets count from after a byte order mark.
        let (before, after) = (LineIndex::new(&before), LineIndex::new(&after));
        let Some(((start, end), text)) = difference(before.text(), after.text()) else { continue };
        let file = Path::new(path).strip_prefix(&check.project.folder).unwrap_or(Path::new(path));
        edits.push(object([
            ("file", file.to_string_lossy().into_owned().into()),
            ("start", start.into()),
            ("end", end.into()),
            ("text", text.into()),
        ]));
    }
    fixed.write(&check.project)?;
    let applied = !edits.is_empty();
    Ok(object([("edits", Value::Array(edits)), ("applied", applied.into())]))
}

fn explanation(_: &Host, arguments: &Object) -> Result<Value, String> {
    let name = text(arguments, "code").unwrap_or_default();
    let code = Code::from_name(name).ok_or_else(|| explain::unknown(name))?;
    let all = examples(code.page());
    let shown = |wrong: bool| {
        let chosen = all.iter().filter(|example| example.wrong == wrong).map(listing);
        Value::from(chosen.collect::<Vec<_>>().join("\n"))
    };
    Ok(object([("text", explain::explain(code).into()), ("wrong", shown(true)), ("right", shown(false))]))
}

fn equivalent(_: &Host, arguments: &Object) -> Result<Value, String> {
    let api = text(arguments, "from").unwrap_or_default();
    let rows = equivalents::find(api);
    if rows.is_empty() {
        return Err(equivalents::unknown(api));
    }
    let shown = rows.into_iter().map(|row| {
        object([
            ("from", Value::Array(row.from.iter().map(|name| (*name).into()).collect())),
            ("framework", row.framework.into()),
            ("rt", row.rt.into()),
            ("example", row.example.into()),
            ("notes", row.notes.into()),
        ])
    });
    Ok(object([("equivalents", Value::Array(shown.collect()))]))
}

/// The code of an example, with the path of each file when it has several.
fn listing(example: &Example) -> String {
    match example.files.as_slice() {
        [(_, text)] => text.clone(),
        files => files.iter().map(|(path, text)| format!("// {path}\n{text}")).collect::<Vec<_>>().concat(),
    }
}

/// The most symbols that a search gives.
const SHOWN: usize = 50;

fn documentation(host: &Host, arguments: &Object) -> Result<Value, String> {
    let query = text(arguments, "query").unwrap_or_default();
    let module = text(arguments, "module");
    docs::search(host, query, module, SHOWN).map_err(|error| match error {
        docs::Unfound::Project(why) => why,
        docs::Unfound::Module => {
            let module = module.unwrap_or_default();
            format!("there is no module `{module}` in this version of rt or in the project; search without `module`")
        }
    })
}

fn typed(host: &Host, arguments: &Object) -> Result<Value, String> {
    let file = text(arguments, "file").unwrap_or_default();
    let number = |name: &str| arguments.get(name).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
    let asked = Position { line: number("line").unwrap_or(u32::MAX), column: number("column").unwrap_or(u32::MAX) };
    let project = host.project().map_err(|error| why(&error))?;
    let path = project.folder.join(file);
    if path.is_dir() || !is_typescript(&path) {
        return Err(format!("`{file}` is not a TypeScript file"));
    }
    let analysis = alone(&project, &path, Threads::of(None), &Disk).map_err(|error| why(&error))?;
    let nothing = || format!("`{file}` has no value at {}:{}", asked.line, asked.column);
    let source = *analysis.graph.entries.first().ok_or_else(nothing)?;
    let index = LineIndex::new(&analysis.sources[source].text);
    let offset = index.offset(asked);
    if index.position(offset) != asked {
        return Err(nothing());
    }
    let units = Units::of(&analysis);
    let ty = units.0.get(&source).and_then(|unit| type_at(&analysis, unit, offset)).ok_or_else(nothing)?;
    let names = Index::of(&analysis, &units).at(source, offset);
    let symbol = names.first().and_then(|name| index.text().get(name.place.start as usize..name.place.end as usize));
    let shown = Value::from(analysis.checked.program.types.display(ty));
    Ok(object([("type", shown)].into_iter().chain(symbol.map(|symbol| ("symbol", symbol.into())))))
}

/// The methods that a route file exports.
const METHODS: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];

/// `rt_routes`.
pub(crate) fn routes(host: &Host, _: &Object) -> Result<Value, String> {
    let (project, routes) = host.routes()?;
    let one = |route: &rtc_resolve::routes::Route| {
        let (kind, methods) = match route.kind {
            EntryKind::Page => ("page", vec![METHODS[0].into()]),
            EntryKind::SiteFile | EntryKind::SocialImage => ("file", vec![METHODS[0].into()]),
            _ => ("endpoint", methods(&project.folder.join(&route.file))),
        };
        let host = route.host.as_deref().map(|host| ("host", host.into()));
        let known = [
            ("pattern", route.pattern.as_str().into()),
            ("methods", Value::Array(methods)),
            ("file", text_of(&route.file).unwrap_or(&route.file).into()),
            ("kind", kind.into()),
        ];
        object(known.into_iter().chain(host))
    };
    Ok(object([("routes", Value::Array(routes.iter().map(one).collect()))]))
}

/// The methods of an endpoint; none when its file does not parse, which `rt_check` says.
fn methods(file: &Path) -> Vec<Value> {
    let ModuleKind::Source(kind) = classify(&file.to_string_lossy()) else { return Vec::new() };
    let module = std::fs::read(file).ok().and_then(|text| parse_file(&text, kind).program);
    let names = module.map(|module| exported(&module)).unwrap_or_default();
    let is_exported = |method: &&str| names.iter().any(|(name, is_type)| name == method && !is_type);
    METHODS.into_iter().filter(is_exported).map(Value::from).collect()
}

/// `rt_test`. Tests that do not compile give no report, and the answer is what the compiler says.
fn test(host: &Host, arguments: &Object) -> Result<Value, String> {
    let filter = text(arguments, "filter").map(str::to_owned);
    let report = (host.test)(&Asked { filter, paths: texts(arguments, "paths") })?;
    let (mut passed, mut failed) = (0_i64, Vec::new());
    for file in list(&report, "files") {
        let path = file.get("path").and_then(Value::as_str).unwrap_or_default();
        for test in list(file, "tests").iter().chain(list(file, "others")) {
            let problems = list(test, "problems");
            if problems.is_empty() {
                passed += 1;
            } else {
                failed.push(failure(path, test, problems));
            }
        }
    }
    Ok(object([("passed", passed.into()), ("failed", Value::Array(failed))]))
}

fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value.get(name).and_then(Value::as_array).unwrap_or_default()
}

/// A test that fails: the first line of its first problem is the message, and what follows is the difference.
fn failure(path: &str, test: &Value, problems: &[Value]) -> Value {
    let said = |problem: &Value| problem.get("text").and_then(Value::as_str).unwrap_or_default().to_owned();
    let all: Vec<String> = problems.iter().map(said).collect();
    let (message, diff) = match all.as_slice() {
        [one] => one.split_once('\n').map_or((one.clone(), None), |(first, rest)| (first.to_owned(), Some(rest))),
        _ => (all.join("\n"), None),
    };
    let name = test.get("name").and_then(Value::as_str).unwrap_or_default();
    let fields = [("name", name.into()), ("file", path.into()), ("message", message.into())];
    object(fields.into_iter().chain(diff.map(|diff| ("diff", diff.into()))))
}

/// `rt_build`. What is wrong in a manifest is a diagnostic of the build, and without a manifest there is nothing to build.
fn build(host: &Host, given: &Object) -> Result<Value, String> {
    if let Err(ProjectError::Missing(why)) = host.project() {
        return Err(why);
    }
    let built = (host.build)(given.get("release").and_then(Value::as_bool).unwrap_or(false));
    let said = built.said.trim();
    let output = (!said.is_empty()).then(|| ("output", said.into()));
    let made = [("ok", built.ok.into()), ("diagnostics", Value::Array(built.diagnostics))];
    Ok(object(made.into_iter().chain(output)))
}
