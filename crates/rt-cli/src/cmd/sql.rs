//! `rt sql`: what the database says of the queries, the types of its tables and the files of its migrations (036
//! FR-012, FR-015, FR-016).

use std::fs;
use std::path::Path;

use rt_project::analysis::{Analysis, analyse};
use rt_project::disk::Disk;
use rt_project::pool::{Threads, deep};
use rt_project::sql::{Query, queries};
use rt_std_sql::failure::Failure;
use rtc_diag::{Code, Diagnostic, Severity};
use rtc_sql::diff::Schema;
use rtc_sql::kinds::Dialect;
use rtc_sql::migrations::{self, FOLDER, Migration};
use rtc_sql::queries::text_of;
use rtc_sql::records::Records;
use rtc_sql::schema::types_of;
use rtc_sql::scratch::{Refused, Scratch};
use rtc_sql::servers::Server;
use rtc_sql::sqlite::Sqlite;

use crate::args::{Invocation, UsageError};
use crate::cmd::check::{in_folder, printed, without_project};
use crate::cmd::members::{Member, Merged};
use crate::cmd::project;
use crate::cmd::session::ready;
use crate::cmd::sql_server::Database;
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
/// What follows the name of the migration with the new values of the enums, and what undoes it.
const OF_VALUES: &str = "_values";
const VALUES_STAY: &str = "-- PostgreSQL takes no value out of an enum.\n";
/// What to do with the migrations of `rt sql diff`.
const READ: &str = "read them before you run them";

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
    match address(invocation, member).split_once(':').map(|(scheme, _)| scheme) {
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

/// The address of the database, which may hold a password.
fn address<'a>(invocation: &'a Invocation, member: &'a Member) -> &'a str {
    invocation.value("--database").unwrap_or_else(|| member.project.manifest.text(ADDRESS))
}

fn migrate(db: &mut dyn Scratch, all: &[Migration]) -> Result<(), Output> {
    all.iter().try_for_each(|one| {
        db.migrate(&one.text).map_err(|refused| wrong(format!("`{FOLDER}/{}`: {refused}", one.file)))
    })
}

/// Gives `act` a scratch database with the migrations of the project, which goes away after it.
fn migrated(
    invocation: &Invocation,
    member: &Member,
    all: &[Migration],
    act: impl FnOnce(&mut dyn Scratch, Dialect) -> Result<Output, Output>,
) -> Result<Output, Output> {
    let dialect = dialect(invocation, member)?;
    if dialect == Dialect::Sqlite {
        let mut db = Sqlite::new().map_err(wrong)?;
        migrate(&mut db, all)?;
        return act(&mut db, dialect);
    }
    let unreachable = |failure: Failure| Output::error(&failure.message, exit::ENVIRONMENT);
    let (database, mut session) = Database::create(address(invocation, member), dialect).map_err(unreachable)?;
    let result = Server::new(&mut session, dialect).map_err(wrong).and_then(|mut db| {
        migrate(&mut db, all)?;
        act(&mut db, dialect)
    });
    session.close();
    let removed = database.remove().map_err(unreachable);
    result.and_then(|output| removed.map(|()| output))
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
    let code = if refused.is_unknown { Code::SqlUnknownColumn } else { Code::SqlRefused };
    code.diagnostic(format!("the database refuses this query: {refused}")).at(query.span, "")
}

fn prepare(invocation: &Invocation, member: &Member) -> Result<Output, Output> {
    let all = of_project(member)?;
    let (found, mut analysis) = read(invocation, member)?;
    let folder = &member.project.folder;
    if invocation.has("--check") {
        return is_current(invocation, folder, &all, &found);
    }
    migrated(invocation, member, &all, |db, dialect| {
        let mut records = Records::default();
        for query in &found {
            match db.describe(&text_of(&query.pieces, dialect)) {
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
    })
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
    let mut types = String::new();
    migrated(invocation, member, &of_project(member)?, |db, dialect| {
        types = types_of(&db.tables().map_err(wrong)?, dialect);
        Ok(Output::default())
    })?;
    let Some(path) = invocation.value("--out") else { return Ok(Output::text(types)) };
    let target = in_folder(invocation, path);
    let written = target.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&target, types));
    written.map_err(|error| Output::error(&format!("cannot write `{path}`: {error}"), exit::ENVIRONMENT))?;
    Ok(told(invocation, format!("wrote `{path}`\n")))
}

/// What a scratch database has once `all` ran in it.
fn made(invocation: &Invocation, member: &Member, all: &[Migration], text: &str) -> Result<Schema, Output> {
    let mut found = None;
    migrated(invocation, member, all, |db, _| {
        if !text.is_empty() {
            db.migrate(text).map_err(|refused| wrong(format!("`{TARGET}`: {refused}")))?;
        }
        found = Some(db.schema().map_err(wrong)?);
        Ok(Output::default())
    })?;
    found.ok_or_else(|| wrong("the database has no schema"))
}

fn diff(invocation: &Invocation, member: &Member) -> Result<Output, Output> {
    let all = of_project(member)?;
    let path = member.project.folder.join(TARGET);
    let text = fs::read_to_string(&path).map_err(|error| wrong(format!("cannot read `{TARGET}`: {error}")))?;
    let (from, to) = (made(invocation, member, &all, "")?, made(invocation, member, &[], &text)?);
    let (values, up, down) = (from.values_to(&to), from.statements_to(&to), to.statements_to(&from));
    let name = invocation.arguments.last().map_or("", String::as_str);
    let mut told_of = String::new();
    if !values.is_empty() {
        let name = format!("{name}{OF_VALUES}");
        told_of += &write(member, &all, &name, (&values, VALUES_STAY), READ)?;
    }
    if !up.is_empty() {
        told_of += &write(member, &of_project(member)?, name, (&up, &down), READ)?;
    }
    if told_of.is_empty() {
        told_of = format!("the migrations already give `{TARGET}`\n");
    }
    Ok(told(invocation, told_of))
}

fn new(invocation: &Invocation, member: &Member) -> Result<Output, Output> {
    let name = invocation.arguments.last().map_or("", String::as_str);
    write(member, &of_project(member)?, name, EMPTY, "write their statements").map(|text| told(invocation, text))
}

/// Writes a migration after `all` and says which files it made and what comes `next`.
fn write(member: &Member, all: &[Migration], name: &str, texts: (&str, &str), next: &str) -> Result<String, Output> {
    let [up, down] = migrations::write(&member.project.folder.join(FOLDER), all, name, texts).map_err(wrong)?;
    Ok(format!("created `{FOLDER}/{up}` and `{FOLDER}/{down}`: {next}\n"))
}
