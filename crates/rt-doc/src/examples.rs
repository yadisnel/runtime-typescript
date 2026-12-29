//! The examples of the comments as programs (062 FR-003): each one is a module with a test that runs its code.

use std::collections::HashSet;
use std::fmt::Write as _;

use rt_json_core::{Value, to_string};
use rt_lint::names::str_text;
use rt_lsp::handlers::bytes_of;
use rt_lsp::outline::What;
use rtc_swc::ast::{ImportSpecifier, ModuleDecl, ModuleItem};
use rtc_syntax::ext::{ModuleKind, classify};
use rtc_syntax::parse::parse_file;

use crate::package::{Item, ModuleDoc, Package};

/// The functions that make a test: an example with one of them is no test itself.
const MAKERS: [&str; 3] = ["test", "describe", "bench"];
/// The name of the test function in an example, which no example uses for something else.
const TEST: &str = "testOfExample";

/// The examples of a module.
#[derive(Clone, Debug)]
pub struct Examples {
    /// The file of the module, in the project.
    pub path: String,
    /// The code of each one.
    pub programs: Vec<String>,
}

/// The examples of a project, by the modules that have them. `import_of` says what an import of a module writes.
#[must_use]
pub fn examples(package: &Package, import_of: &dyn Fn(&ModuleDoc) -> String) -> Vec<Examples> {
    let names: Vec<(&str, String)> =
        package.modules.iter().map(|module| (module.name.as_str(), import_of(module))).collect();
    let of_module = |module: &ModuleDoc| {
        let mut programs = Vec::new();
        for item in module.items.iter().filter(|item| item.from.is_none()) {
            for item in std::iter::once(item).chain(&item.members) {
                let count = item.comment.examples.len();
                for (at, code) in item.comment.examples.iter().enumerate() {
                    let number = if count == 1 { String::new() } else { format!(" {}", at + 1) };
                    let title = format!("example{number} of {}", item.name);
                    programs.push(program(code, &title, &Around { module, names: &names }));
                }
            }
        }
        (!programs.is_empty()).then(|| Examples { path: module.path.clone(), programs })
    };
    package.modules.iter().filter_map(of_module).collect()
}

struct Around<'a> {
    module: &'a ModuleDoc,
    /// What an import of each module of the project writes.
    names: &'a [(&'a str, String)],
}

impl Around<'_> {
    fn import_of(&self, module: &str) -> Option<&str> {
        self.names.iter().find(|(name, _)| *name == module).map(|(_, import)| import.as_str())
    }
}

fn quoted(text: &str) -> String {
    to_string(&Value::from(text)).unwrap_or_default()
}

/// The parts of an example: what goes at the top of its module, what goes in its test and the names it imports. The
/// whole goes to the test when it does not parse, and the compiler says why.
fn split(code: &str, around: &Around<'_>) -> (String, String, HashSet<String>) {
    let mut imported = HashSet::new();
    let ModuleKind::Source(kind) = classify("example.ts") else { return (String::new(), code.to_owned(), imported) };
    let Some(module) = parse_file(code.as_bytes(), kind).program else {
        return (String::new(), code.to_owned(), imported);
    };
    let (mut top, mut body, mut last) = (String::new(), String::new(), 0);
    for item in &module.body {
        let ModuleItem::ModuleDecl(declared) = item else { continue };
        let range = bytes_of(item);
        body.push_str(&code[last..range.start]);
        last = range.end;
        let mut text = code[range.clone()].to_owned();
        if let ModuleDecl::Import(import) = declared {
            imported.extend(import.specifiers.iter().map(|specifier| match specifier {
                ImportSpecifier::Named(one) => one.local.sym.to_string(),
                ImportSpecifier::Default(one) => one.local.sym.to_string(),
                ImportSpecifier::Namespace(one) => one.local.sym.to_string(),
            }));
            if let Some(from) = around.import_of(str_text(&import.src)) {
                let at = bytes_of(&*import.src);
                text.replace_range(at.start - range.start..at.end - range.start, &quoted(from));
            }
        }
        top.push_str(text.trim());
        top.push('\n');
    }
    body.push_str(&code[last..]);
    (top, body, imported)
}

/// The module of an example.
fn program(code: &str, title: &str, around: &Around<'_>) -> String {
    let (top, body, imported) = split(code, around);
    let used = words(code);
    let is_missing =
        |item: &&Item| !item.name.contains('.') && used.contains(&*item.name) && !imported.contains(&item.name);
    let names: Vec<String> = around
        .module
        .items
        .iter()
        .filter(is_missing)
        .map(|item| match item.what {
            Some(What::Interface | What::Alias) => format!("type {}", item.name),
            _ => item.name.clone(),
        })
        .collect();
    let mut out = top;
    if let Some(from) = around.import_of(&around.module.name).filter(|_| !names.is_empty()) {
        let _ = writeln!(out, "import {{ {} }} from {};", names.join(", "), quoted(from));
    }
    let makes_tests = MAKERS.iter().any(|maker| code.lines().any(|line| line.starts_with(&format!("{maker}("))));
    let body = body.trim();
    if makes_tests {
        return format!("{out}\n{body}\n");
    }
    format!(
        "import {{ test as {TEST} }} from \"rt:test\";\n{out}\n{TEST}({}, async () => {{\n{body}\n}});\n",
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
    use super::{Around, program};
    use crate::comment::Comment;
    use crate::package::{Item, ModuleDoc};
    use rt_lsp::outline::What;

    fn item(name: &str, what: What) -> Item {
        let (signature, comment) = (String::new(), Comment::default());
        Item { name: name.to_owned(), what: Some(what), signature, comment, members: Vec::new(), from: None }
    }

    fn made(code: &str) -> String {
        let items = vec![item("half", What::Function), item("Size", What::Interface), item("other", What::Const)];
        let module = ModuleDoc { name: "sizes".to_owned(), path: "src/mod.ts".to_owned(), text: String::new(), items };
        let names = [("sizes", "../../src/mod.ts".to_owned())];
        program(code, "example of half", &Around { module: &module, names: &names })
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
