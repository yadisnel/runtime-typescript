//! What a project has for its data, whatever its framework is: the schemas and the queries of a library are converted in
//! their files, before the framework moves them.

mod drizzle;
mod facts;
mod prisma;
mod reader;
mod sql;
mod zod;

use std::collections::HashSet;

use rtc_swc::ast::{Expr, Lit, ModuleItem, Stmt};

use crate::edits::{Edits, range};
use crate::place::{Imports, import_lines};
use crate::react::names::Alias;
use crate::report::Report;
use crate::source::{Read, read};
use crate::tidy::{tidy, unused_imports};
use crate::{File, Migrated};

/// The changes of a file.
struct Texts {
    /// Its place among the files that have no syntax error.
    file: usize,
    edits: Edits,
    /// What it needs from rt.
    imports: Imports,
}

/// What a project has for its database.
struct Database {
    migration: String,
    /// The address for `rt.toml`, when the program has it written.
    url: Option<String>,
}

/// The conversion of the library of a database.
struct Made {
    texts: Vec<Texts>,
    database: Database,
}

/// Where the statements that make the tables go.
const MIGRATION: &str = "migrations/0001_schema.sql";

/// Converts the data of a project, and the rest with `framework`. Its specifiers may start with `alias`.
pub fn through(files: &[File], alias: Option<&Alias>, framework: impl Fn(&[File]) -> Migrated) -> Migrated {
    let mut report = Report::of(files);
    let is_schema = |file: &&File| file.path.ends_with(prisma::END);
    let (schemas, files): (Vec<&File>, Vec<&File>) = files.iter().partition(is_schema);
    let (schemas, files): (Vec<File>, Vec<File>) =
        (schemas.into_iter().cloned().collect(), files.into_iter().cloned().collect());
    let changed = zod(&files, alias, &mut report);
    let (changed, database) = of_database(&changed, &schemas, alias, &mut report);
    let mut migrated = framework(&changed);
    report.join(migrated.report);
    migrated.report = report;
    if let Some(own) = database {
        migrated.files.push(File { path: MIGRATION.to_owned(), text: own.migration });
        migrated.files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        migrated.database = own.url;
    } else if !schemas.is_empty() {
        migrated.files.extend(schemas);
        migrated.files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    }
    migrated
}

fn zod(files: &[File], alias: Option<&Alias>, report: &mut Report) -> Vec<File> {
    let modules: Vec<Read<'_>> = files.iter().filter_map(read).collect();
    let texts = zod::convert(&modules, alias, report);
    made(files, &modules, &texts, report)
}

fn of_database(
    files: &[File],
    schemas: &[File],
    alias: Option<&Alias>,
    report: &mut Report,
) -> (Vec<File>, Option<Database>) {
    let modules: Vec<Read<'_>> = files.iter().filter_map(read).collect();
    let own = drizzle::convert(&modules, alias, report);
    match own.or_else(|| prisma::convert(schemas, &modules, alias, report)) {
        Some(own) => (made(files, &modules, &own.texts, report), Some(own.database)),
        None => (files.to_vec(), None),
    }
}

/// The files with their changes made.
fn made(files: &[File], modules: &[Read<'_>], texts: &[Texts], report: &mut Report) -> Vec<File> {
    let mut out = files.to_vec();
    for own in texts {
        let module = &modules[own.file];
        let Some(text) = own.edits.made(module.text, 0..module.text.len()) else {
            report.left_whole((module.path, module.text), "two changes are at the same place");
            continue;
        };
        let file = File { path: module.path.to_owned(), text: with_imports(&text, module, &own.imports) };
        let original = File { path: module.path.to_owned(), text: module.text.to_owned() };
        let file = tidy(file, &HashSet::new(), &unused_imports(&original));
        out.iter_mut().filter(|other| other.path == file.path).for_each(|other| other.text.clone_from(&file.text));
    }
    out
}

/// `text` with `imports` before its first statement, which may be the one that says where its code runs.
fn with_imports(text: &str, module: &Read<'_>, imports: &Imports) -> String {
    let is_directive = |item: &&ModuleItem| matches!(item, ModuleItem::Stmt(Stmt::Expr(own)) if matches!(own.expr.as_ref(), Expr::Lit(Lit::Str(_))));
    let first = module.ast.body.iter().find(|item| !is_directive(item));
    // What goes before the first statement, comments and all, does not change.
    let start = first.map_or(0, |item| range(item).start);
    let (before, rest) = text.split_at_checked(start).unwrap_or(("", text));
    format!("{before}{}{rest}", import_lines(imports))
}
