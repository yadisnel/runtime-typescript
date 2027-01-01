//! The examples of the comments as programs: each one is a module with a test that runs its code. One of several files
//! names each of them in a comment (`// src/likes.server.ts`), and the last one has the test.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::Path;

use rt_json_core::{Value, to_string};
use rt_lint::names::str_text;
use rt_lsp::handlers::bytes_of;
use rt_lsp::outline::What;
use rtc_diag::examples::files;
use rtc_swc::ast::{ImportSpecifier, ModuleDecl, ModuleItem, Stmt};
use rtc_syntax::parse::{FileKind, parse_whole};

use crate::package::{ModuleDoc, Package};

/// The functions that make a test: an example with one of them is no test itself.
const MAKERS: [&str; 3] = ["test", "describe", "bench"];
/// The name of the test function in an example, which no example uses for something else.
const TEST: &str = "testOfExample";

/// The examples of a module.
#[derive(Clone, Debug)]
pub struct Examples {
    /// The file of the module, in the project.
    pub path: String,
    /// Each one.
    pub programs: Vec<Program>,
}

/// An example as a module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// Its code.
    pub code: String,
    /// The extension of its file: `tsx` when it has elements.
    pub extension: &'static str,
    /// The path of its file, when it has others, which are in `beside`.
    pub path: Option<String>,
    /// The paths of its other files, each with its code.
    pub beside: Vec<(String, String)>,
}

/// The extension of the file of some code: `tsx` when only that makes it right.
#[must_use]
pub fn extension(code: &str) -> &'static str {
    let is_right = |kind| parse_whole(code, kind).is_some();
    if !is_right(FileKind::Ts) && is_right(FileKind::Tsx) { "tsx" } else { "ts" }
}

/// The examples of a project, by the modules that have them. `import_of` says what an import of a module writes;
/// nothing for one whose names every module has.
#[must_use]
pub fn examples(package: &Package, import_of: &dyn Fn(&ModuleDoc) -> Option<String>) -> Vec<Examples> {
    let names = names_of(package, import_of);
    let of_module = |module: &ModuleDoc| {
        let mut programs = Vec::new();
        for item in module.items.iter().filter(|item| item.from.is_none()) {
            for item in std::iter::once(item).chain(&item.members) {
                let count = item.comment.examples.len();
                for (at, code) in item.comment.examples.iter().enumerate() {
                    let number = if count == 1 { String::new() } else { format!(" {}", at + 1) };
                    let title = format!("example{number} of {}", item.name);
                    programs.push(example(code, &title, (module, &names)));
                }
            }
        }
        (!programs.is_empty()).then(|| Examples { path: module.path.clone(), programs })
    };
    package.modules.iter().filter_map(of_module).collect()
}

/// Whether an example has several files.
fn has_files(code: &str) -> bool {
    files(&code.lines().collect::<Vec<_>>()).len() > 1
}

/// The example `code` as a program.
fn example(code: &str, title: &str, (module, names): (&ModuleDoc, &[(&str, String)])) -> Program {
    let mut beside = files(&code.lines().collect::<Vec<_>>());
    let own = beside.pop().filter(|_| !beside.is_empty());
    // The one of several files has a folder, from which the project is farther.
    let up = own.as_ref().map_or_else(String::new, |(path, _)| "../".repeat(path.split('/').count()));
    let (path, code) = own.map_or((None, code.to_owned()), |(path, code)| (Some(path), code));
    let code = program(&code, title, &Around { module, names, up });
    Program { extension: extension(&code), code, path, beside }
}

/// The modules that an import can name, each with what it writes.
fn names_of<'p>(package: &'p Package, import_of: &dyn Fn(&ModuleDoc) -> Option<String>) -> Vec<(&'p str, String)> {
    let with_import = |module: &'p ModuleDoc| import_of(module).map(|import| (module.name.as_str(), import));
    package.modules.iter().filter_map(with_import).collect()
}

/// What a module of the standard library calls another one of it; nothing for those whose names every module has, which
/// are in a folder without a `mod.ts` (`contracts/resolution.md`).
#[must_use]
pub fn library_import(library: &Path, module: &ModuleDoc) -> Option<String> {
    let folder = Path::new(&module.path).parent()?;
    library.join(folder).join("mod.ts").is_file().then(|| module.name.clone())
}

/// An example that says what it writes, as a module whose function `run` runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    /// What it is an example of, for the name of a file.
    pub name: String,
    /// Its code.
    pub code: String,
    /// The lines that it says that it writes.
    pub output: String,
}

/// The examples of a project that say what they write: every call of `console.log` has it in a comment at the end of its
/// line. Those with elements, with tests of their own or with several files are not among them.
#[must_use]
pub fn told(package: &Package, import_of: &dyn Fn(&ModuleDoc) -> Option<String>) -> Vec<Told> {
    let names = names_of(package, import_of);
    let mut out = Vec::new();
    for module in &package.modules {
        let own = module.items.iter().filter(|item| item.from.is_none());
        for item in own.flat_map(|item| std::iter::once(item).chain(&item.members)) {
            for code in &item.comment.examples {
                let Some(output) =
                    output_of(code).filter(|_| !makes_tests(code) && extension(code) == "ts" && !has_files(code))
                else {
                    continue;
                };
                let (top, body) = parts(code, &Around { module, names: &names, up: String::new() });
                // With a number, since `ok` and `Ok` are one file in some systems.
                let name = format!("{}-{}-{}", module.name, item.name, out.len());
                let name = name.replace(|c: char| !c.is_alphanumeric(), "-");
                let code =
                    format!("{top}\nexport async function run(): Promise<string> {{\n{body}\nreturn \"\";\n}}\n");
                out.push(Told { name, code, output });
            }
        }
    }
    out
}

/// What an example says that it writes; none when it does not say it of every line, or writes nothing.
fn output_of(code: &str) -> Option<String> {
    let calls = code.lines().filter(|line| line.contains("console.log("));
    let said: Option<Vec<&str>> = calls.map(|line| line.split_once("); // ").map(|(_, said)| said)).collect();
    said.filter(|said| !said.is_empty()).map(|said| said.join("\n") + "\n")
}

struct Around<'a> {
    module: &'a ModuleDoc,
    /// What an import of each module of the project writes.
    names: &'a [(&'a str, String)],
    /// The way from the folder of the example to that of the others.
    up: String,
}

impl Around<'_> {
    fn import_of(&self, module: &str) -> Option<String> {
        let (_, import) = self.names.iter().find(|(name, _)| *name == module)?;
        let up = if import.starts_with('.') { self.up.as_str() } else { "" };
        Some(format!("{up}{import}"))
    }
}

fn quoted(text: &str) -> String {
    to_string(&Value::from(text)).unwrap_or_default()
}

/// The parts of an example: what goes at the top of its module, what goes in its test and the names it imports. The
/// whole goes to the test when it does not parse, and the compiler says why.
fn split(code: &str, around: &Around<'_>) -> (String, String, HashSet<String>) {
    let mut imported = HashSet::new();
    let parsed = parse_whole(code, FileKind::Ts).or_else(|| parse_whole(code, FileKind::Tsx));
    let Some(module) = parsed else {
        return (String::new(), code.to_owned(), imported);
    };
    let (mut top, mut body, mut last) = (String::new(), String::new(), 0);
    // What an example exports is at the top, and there it needs what the example declares.
    let is_import = |one: &ModuleDecl| matches!(one, ModuleDecl::Import(_));
    let has_exports = module.body.iter().any(|item| matches!(item, ModuleItem::ModuleDecl(one) if !is_import(one)));
    for item in &module.body {
        let is_at_top = match item {
            ModuleItem::ModuleDecl(_) => true,
            ModuleItem::Stmt(statement) => has_exports && matches!(statement, Stmt::Decl(_)),
        };
        if !is_at_top {
            continue;
        }
        let range = bytes_of(item);
        body.push_str(&code[last..range.start]);
        last = range.end;
        let mut text = code[range.clone()].to_owned();
        if let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item {
            imported.extend(import.specifiers.iter().map(|specifier| match specifier {
                ImportSpecifier::Named(one) => one.local.sym.to_string(),
                ImportSpecifier::Default(one) => one.local.sym.to_string(),
                ImportSpecifier::Namespace(one) => one.local.sym.to_string(),
            }));
            if let Some(from) = around.import_of(str_text(&import.src)) {
                let at = bytes_of(&*import.src);
                text.replace_range(at.start - range.start..at.end - range.start, &quoted(&from));
            }
        }
        top.push_str(text.trim());
        top.push('\n');
    }
    body.push_str(&code[last..]);
    (top, body, imported)
}

/// Whether an example has tests of its own.
fn makes_tests(code: &str) -> bool {
    MAKERS.iter().any(|maker| code.lines().any(|line| line.starts_with(&format!("{maker}("))))
}

/// The top of the module of an example, with what it uses of its own module, and what runs.
fn parts(code: &str, around: &Around<'_>) -> (String, String) {
    let (top, body, imported) = split(code, around);
    let used = words(code);
    let mut names: Vec<String> = Vec::new();
    for item in &around.module.items {
        // An item of a namespace comes with it.
        let own = item.name.split('.').next().unwrap_or_default();
        let is_type = own == item.name && matches!(item.what, Some(What::Interface | What::Alias));
        let name = if is_type { format!("type {own}") } else { own.to_owned() };
        if used.contains(own) && !imported.contains(own) && !names.contains(&name) {
            names.push(name);
        }
    }
    let mut out = top;
    if let Some(from) = around.import_of(&around.module.name).filter(|_| !names.is_empty()) {
        let _ = writeln!(out, "import {{ {} }} from {};", names.join(", "), quoted(&from));
    }
    (out, body.trim().to_owned())
}

/// The module of an example, with a test that runs it.
fn program(code: &str, title: &str, around: &Around<'_>) -> String {
    let (top, body) = parts(code, around);
    if makes_tests(code) {
        return format!("{top}\n{body}\n");
    }
    format!(
        "import {{ test as {TEST} }} from \"rt:test\";\n{top}\n{TEST}({}, async () => {{\n{body}\n}});\n",
        quoted(title)
    )
}

/// The names that a text has, apart from those of a member after a dot.
fn words(code: &str) -> HashSet<&str> {
    let is_part = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let mut out = HashSet::new();
    let mut rest = code;
    while let Some(at) = rest.find(is_part) {
        let end = rest[at..].find(|c| !is_part(c)).map_or(rest.len(), |length| at + length);
        let before = &rest[..at];
        if !before.ends_with('.') || before.ends_with("...") {
            out.insert(&rest[at..end]);
        }
        rest = &rest[end..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Around, example, extension, output_of, program};
    use crate::comment::Comment;
    use crate::package::{Item, ModuleDoc};
    use rt_lsp::outline::What;

    fn item(name: &str, what: What) -> Item {
        let (signature, comment) = (String::new(), Comment::default());
        Item { name: name.to_owned(), what: Some(what), signature, comment, members: Vec::new(), from: None }
    }

    fn made(code: &str) -> String {
        let items = vec![item("half", What::Function), item("Size", What::Interface), item("other", What::Const)];
        let of_space = [item("unit.inch", What::Const), item("unit.Name", What::Alias)];
        let items = items.into_iter().chain(of_space).collect();
        let module = ModuleDoc { name: "sizes".to_owned(), path: "src/mod.ts".to_owned(), text: String::new(), items };
        let names = [("sizes", "../../src/mod.ts".to_owned())];
        program(code, "example of half", &Around { module: &module, names: &names, up: String::new() })
    }

    #[test]
    fn an_example_imports_what_it_uses_of_its_module() {
        let code = "const size: Size = { n: half(4) };\nconsole.log(size.other);";
        let whole = "import { test as testOfExample } from \"rt:test\";\n\
                     import { half, type Size } from \"../../src/mod.ts\";\n\n\
                     testOfExample(\"example of half\", async () => {\n\
                     const size: Size = { n: half(4) };\nconsole.log(size.other);\n});\n";
        assert_eq!(made(code), whole);
    }

    #[test]
    fn an_example_has_the_files_that_it_names() {
        let items = vec![item("half", What::Function)];
        let module = ModuleDoc { name: "sizes".to_owned(), path: "src/mod.ts".to_owned(), text: String::new(), items };
        let names = [("sizes", "../../../src/mod.ts".to_owned())];
        let code = "// src/four.ts\nexport const four = 4;\n// src/use.tsx\nimport { four } from \"./four.ts\";\n\
                    export const shown = <p>{half(four)}</p>;\n";
        let made = example(code, "example of half", (&module, &names));
        assert_eq!(made.beside, [("src/four.ts".to_owned(), "export const four = 4;\n".to_owned())]);
        assert_eq!((made.path.as_deref(), made.extension), (Some("src/use.tsx"), "tsx"));
        assert!(made.code.contains("import { half } from \"../../../../../src/mod.ts\";\n"), "{}", made.code);
        let alone = example("half(4);\n", "example of half", (&module, &names));
        assert!(alone.path.is_none() && alone.beside.is_empty());
        assert!(alone.code.contains("import { half } from \"../../../src/mod.ts\";\n"), "{}", alone.code);
    }

    #[test]
    fn an_example_says_what_it_writes_or_does_not() {
        assert_eq!(output_of("console.log(half(4)); // 2\nconsole.log(\"a\"); // a"), Some("2\na\n".to_owned()));
        assert_eq!(output_of("console.log(half(4)); // 2\nconsole.log(half(2));"), None);
        assert_eq!(output_of("half(4);"), None);
    }

    #[test]
    fn an_example_with_elements_is_a_file_of_them() {
        let made = made("import { For } from \"rt:ui\";\nconst list = <p>{half(4)}</p>;");
        assert!(made.contains("import { For } from \"rt:ui\";\nimport { half } from"), "{made}");
        assert_eq!((extension(&made), extension("half(4);"), extension("half(")), ("tsx", "ts", "ts"));
    }

    #[test]
    fn what_an_example_exports_is_beside_what_it_declares() {
        let made = made("function twice() {\n  return half(8);\n}\nexport const GET = twice;\ntwice();");
        let top = "function twice() {\n  return half(8);\n}\nexport const GET = twice;\n";
        assert!(made.contains(top) && made.contains("async () => {\ntwice();\n});"), "{made}");
    }

    #[test]
    fn an_example_imports_a_namespace_once() {
        let made = made("const name: unit.Name = \"inch\";\nconsole.log(name, unit.inch);");
        assert!(made.contains("\nimport { unit } from \"../../src/mod.ts\";\n"), "{made}");
    }

    #[test]
    fn the_imports_of_an_example_stay_at_the_top_and_find_the_module() {
        let code =
            "import { half as part } from \"sizes\";\nimport { join } from \"rt:path\";\n\npart(join(\"a\").length);";
        let made = made(code);
        let top = "import { half as part } from \"../../src/mod.ts\";\nimport { join } from \"rt:path\";\n";
        assert!(made.contains(top) && made.contains("async () => {\npart(join(\"a\").length);\n});"), "{made}");
    }

    #[test]
    fn an_example_with_tests_makes_its_own() {
        let made = made("import { test } from \"rt:test\";\ntest(\"it\", () => {\n  half(2);\n});");
        assert!(
            made.ends_with("\n\ntest(\"it\", () => {\n  half(2);\n});\n") && !made.contains("testOfExample"),
            "{made}"
        );
    }
}
