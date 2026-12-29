//! `rt sql`: what the database says of the queries, the types of its tables and the files of its migrations (036
//! FR-012, FR-015, FR-016).

use std::fs;
use std::path::Path;

use rt_project::analysis::{Analysis, analyse};
use rt_project::disk::Disk;
use rt_project::pool::{Threads, deep};
use rt_project::sql::{Query, queries};
use rtc_diag::{Code, Diagnostic, Severity};
use rtc_sql::diff::statements;
use rtc_sql::kinds::Dialect;
use rtc_sql::migrations::{self, FOLDER, Migration};
use rtc_sql::queries::text_of;
use rtc_sql::records::Records;
use rtc_sql::schema::types_of;
use rtc_sql::scratch::{Refused, Scratch};
use rtc_sql::sqlite::Sqlite;

use crate::args::{Invocation, UsageError};
use crate::cmd::check::{in_folder, printed, without_project};
use crate::cmd::members::{Member, Merged};
use crate::cmd::project;
use crate::cmd::session::ready;
use crate::commands::{Output, exit};

/// The file with the schema that `rt sql diff` goes to.
const TARGET: &str = "schema.sql";
/// The key of `rt.toml` with the address of the database.
const ADDRESS: &str = "database.url";
/// The families of the errors of a module that cannot be read.
const UNREAD: [&str; 2] = ["syntax::", "module::"];
/// What `rt sql new` writes in its two files.
const EMPTY: (&str, &str) =
    ("-- The statements of this migration.\n", "-- The statements that undo it, in the opposite order.\n");

/// Runs one of the actions.
pub fn run(invocation: &Invocation) -> Output {
    let usage = |message: String| Output::usage(&UsageError { message, command: Some(invocation.command.name) });
    let arguments: Vec<&str> = invocation.arguments.iter().map(String::as_str).collect();
    let action = match arguments.as_slice() {
        ["prepare"] => prepare,
        ["schema"] => schema,
        ["diff" | "new", name] if !migrations::is_name(name) => {
            return usage(format!("`{name}` cannot name a migration: use letters, digits, `_` and `-`"));
        }
        ["diff", _] => diff,
        ["new", _] => new,
        _ => return usage("the actions are `prepare`, `schema`, `diff <name>` and `new <name>`".to_owned()),
    };
    match project(invocation).and_then(|project| ready(invocation, project)) {
        Ok(project) => {
            let member = Member { project, paths: Vec::new(), path: None };
            action(invocation, &member).unwrap_or_else(|output| output)
        }
        Err(error) => without_project(invocation, error),
    }
}

/// An error that the person corrects in the project.
fn wrong(error: impl std::fmt::Display) -> Output {
    Output::error(&error.to_string(), exit::FAILURE)
}

fn told(invocation: &Invocation, message: String) -> Output {
    if invocation.has("--quiet") { Output::default() } else { Output::note(message) }
}

fn of_project(member: &Member) -> Result<Vec<Migration>, Output> {
    migrations::read(&member.project.folder.join(FOLDER)).map_err(wrong)
}

/// The database that an address is of. The message of a wrong one does not have it, because it may hold a password.
fn dialect(invocation: &Invocation, member: &Member) -> Result<Dialect, Output> {
    let address = invocation.value("--database").unwrap_or_else(|| member.project.manifest.text(ADDRESS));
    match address.split_once(':').map(|(scheme, _)| scheme) {
        Some("sqlite") => Ok(Dialect::Sqlite),
        Some("postgres" | "postgresql") => Ok(Dialect::Postgres),
        Some("mysql" | "mariadb") => Ok(Dialect::MySql),
        _ => {
            let message = "say which database it is with `--database` or `url` in `[database]` of `rt.toml`: \
                           `sqlite:app.db`, `postgres://…` or `mysql://…`";
            Err(Output::error(message, exit::CONFIGURATION))
        }
    }
}

/// The scratch database of the project, with its migrations.
fn migrated(invocation: &Invocation, member: &Member, all: &[Migration]) -> Result<Sqlite, Output> {
    if dialect(invocation, member)? != Dialect::Sqlite {
        let message = "this version of rt prepares the queries of SQLite only";
        return Err(Output::error(message, exit::ENVIRONMENT));
    }
    let mut db = Sqlite::new().map_err(wrong)?;
    for one in all {
        db.migrate(&one.text).map_err(|refused| wrong(format!("`{FOLDER}/{}`: {refused}", one.file)))?;
    }
    Ok(db)
}

/// The queries of the project, and the project. Only what leaves a module unread stops the command: the rows of a query
/// without a record have no fields yet, so the program has errors of types until this writes it.
fn read(invocation: &Invocation, member: &Member) -> Result<(Vec<Query>, Analysis), Output> {
    let threads = Threads::of(invocation.value("--jobs"));
    let mut analysis =
        deep(|| analyse(&member.project, &[], threads, &Disk)).map_err(|error| without_project(invocation, error))?;
    analysis
        .found
        .retain(|one| UNREAD.iter().any(|start| one.code.starts_with(start)) && one.severity == Severity::Error);
    if analysis.found.is_empty() {
        let queries = queries(&analysis);
        return Ok((queries, analysis));
    }
    Err(shown(invocation, member, analysis))
}

fn shown(invocation: &Invocation, member: &Member, analysis: Analysis) -> Output {
    let mut merged = Merged::of(std::slice::from_ref(member));
    merged.add(member, analysis.found, analysis.sources);
    let report = merged.report(false);
    Output { code: exit::FAILURE, ..printed(invocation, &report, &merged.sources) }
}

/// What the database has against a query.
fn refusal(query: &Query, refused: &Refused) -> Diagnostic {
    let is_name = ["no such column", "no such table"].iter().any(|start| refused.message.starts_with(start));
    let code = if is_name { Code::SqlUnknownColumn } else { Code::SqlRefused };
    code.diagnostic(format!("the database refuses this query: {refused}")).at(query.span, "")
}

fn prepare(invocation: &Invocation, member: &Member) -> Result<Output, Output> {
    let all = of_project(member)?;
    let (found, mut analysis) = read(invocation, member)?;
    let folder = &member.project.folder;
    if invocation.has("--check") {
        return is_current(invocation, folder, &all, &found);
    }
    let mut db = migrated(invocation, member, &all)?;
    let mut records = Records::default();
    for query in &found {
        match db.describe(&text_of(&query.pieces, Dialect::Sqlite)) {
            Ok(record) => records.add(record),
            Err(refused) => analysis.found.push(refusal(query, &refused)),
        }
    }
    if !analysis.found.is_empty() {
        return Err(shown(invocation, member, analysis));
    }
    let changed = records.write(folder, &migrations::hash(&all)).map_err(wrong)?;
    let noun = if found.len() == 1 { "query" } else { "queries" };
    Ok(told(invocation, format!("prepared {} {noun}: {changed} files changed\n", found.len())))
}

/// `--check`: whether the records are those of these queries and of these migrations. It asks no database.
fn is_current(invocation: &Invocation, folder: &Path, all: &[Migration], found: &[Query]) -> Result<Output, Output> {
    let old = |why: &str| wrong(format!("{why}; run `rt sql prepare` and commit `{}`", rtc_sql::records::FOLDER));
    let records = Records::read(folder).map_err(wrong)?;
    if found.is_empty() && records.is_empty() {
        return Ok(told(invocation, "the project has no queries\n".to_owned()));
    }
    if Records::migrations(folder).map_err(wrong)? != migrations::hash(all) {
        return Err(old("the migrations changed after the records of the queries"));
    }
    let used: Vec<_> = found.iter().filter_map(|query| records.of(&query.pieces)).collect();
    if used.len() < found.len() {
        return Err(old("a query has no record"));
    }
    if records.iter().any(|record| !used.contains(&record)) {
        return Err(old("a record is of no query"));
    }
    Ok(told(invocation, "the records of the queries are current\n".to_owned()))
}

fn schema(invocation: &Invocation, member: &Member) -> Result<Output, Output> {
    let mut db = migrated(invocation, member, &of_project(member)?)?;
    let types = types_of(&db.tables().map_err(wrong)?, Dialect::Sqlite);
    let Some(path) = invocation.value("--out") else { return Ok(Output::text(types)) };
    let target = in_folder(invocation, path);
    let written = target.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&target, types));
    written.map_err(|error| Output::error(&format!("cannot write `{path}`: {error}"), exit::ENVIRONMENT))?;
    Ok(told(invocation, format!("wrote `{path}`\n")))
}

fn diff(invocation: &Invocation, member: &Member) -> Result<Output, Output> {
    let all = of_project(member)?;
    let path = member.project.folder.join(TARGET);
    let text = fs::read_to_string(&path).map_err(|error| wrong(format!("cannot read `{TARGET}`: {error}")))?;
    let mut target = Sqlite::new().map_err(wrong)?;
    let from = migrated(invocation, member, &all)?.definitions().map_err(wrong)?;
    target.migrate(&text).map_err(|refused| wrong(format!("`{TARGET}`: {refused}")))?;
    let to = target.definitions().map_err(wrong)?;
    let (up, down) = (statements(&from, &to), statements(&to, &from));
    if up.is_empty() {
        return Ok(told(invocation, format!("the migrations already give `{TARGET}`\n")));
    }
    write(invocation, member, &all, (&up, &down), "read them before you run them")
}

fn new(invocation: &Invocation, member: &Member) -> Result<Output, Output> {
    write(invocation, member, &of_project(member)?, EMPTY, "write their statements")
}

fn write(
    invocation: &Invocation,
    member: &Member,
    all: &[Migration],
    texts: (&str, &str),
    next: &str,
) -> Result<Output, Output> {
    let name = invocation.arguments.last().map_or("", String::as_str);
    let [up, down] = migrations::write(&member.project.folder.join(FOLDER), all, name, texts).map_err(wrong)?;
    Ok(told(invocation, format!("created `{FOLDER}/{up}` and `{FOLDER}/{down}`: {next}\n")))
}
