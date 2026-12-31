//! The tables and the queries of Drizzle as a migration and templates of `sql`. The schema is converted whole, and a
//! statement of the first level of a file with all its queries, or they stay.

mod queries;
mod schema;

use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

use rtc_swc::ast::{
    ArrowFunctionBody, Callee, Decl, Expr, ExprStmt, ModuleDecl, ModuleItem, Pat, Prop, PropOrSpread, Stmt,
    TsEntityName, TsType, TsTypeQueryExpr,
};
use rtc_syntax::walk::{Visit, walk_decl, walk_expr, walk_stmt, walk_type};

use super::facts::{Facts, Key, Origin, facts, origin};
use super::reader::{Left, Reader, steps};
use super::sql::client::{BESIDE, Client, drivers, is_passed, opened};
use super::sql::table::{Choices, Dialect, Table, migration};
use super::sql::values::Scope;
use super::{Database, Made, Texts};
use crate::edits::{Edits, range, text_of};
use crate::place::specifier;
use crate::react::names::Alias;
use crate::react::values::peeled;
use crate::report::Report;
use crate::source::Read;
use queries::{Tables, Writer};

const OTHER: Left = "it uses something of Drizzle that has no template of `sql`";
const VALUE: Left = "the program gives a table or the database to something else";
const NOT_AWAITED: Left = "a query is not awaited where it is written";
const TAKEN: Left = "the file has something with the name of what it needs";
const CLIENT: Left = "the address of the database is not written there";
const DATABASES: Left = "the project has more than one database, or none, with these tables";
const CIRCLE: Left = "two tables have keys of each other";
const TOGETHER: Left = "the schema is converted whole, and another part of it is left";

/// Converts the tables and the queries; nothing when the project has none that can be.
pub fn convert(modules: &[Read<'_>], alias: Option<&Alias>, report: &mut Report) -> Option<Made> {
    let facts = facts(modules, alias);
    let reader = Reader { modules, facts: &facts };
    let schema = Schema::of(reader, report)?;
    Some(schema.converted(reader, report))
}

struct Schema {
    tables: Tables,
    dialect: Dialect,
    enums: BTreeMap<Key, Choices>,
    client: Client,
    migration: String,
}

impl Schema {
    /// Reads the whole schema. What is wrong with it goes to the report.
    fn of(reader: Reader<'_, '_>, report: &mut Report) -> Option<Self> {
        let keys: Vec<Key> = reader.facts.iter().enumerate().flat_map(|(file, own)| keys(file, own)).collect();
        let is_table = |key: &&Key| reader.is_table(key);
        let read: Vec<_> = keys.iter().filter(is_table).map(|key| (key, reader.table(key))).collect();
        let first = read.first()?.0.clone();
        let mut wrong: Vec<(&Key, Left)> =
            read.iter().filter_map(|(key, own)| own.as_ref().err().map(|why| (*key, *why))).collect();
        let good: Vec<(&Key, Dialect, Table)> =
            read.iter().filter_map(|(key, own)| own.clone().ok().map(|(dialect, own)| (*key, dialect, own))).collect();
        let dialects: Vec<Dialect> = good.iter().map(|(_, dialect, _)| *dialect).collect();
        let clients: Vec<(&Key, &Expr)> =
            keys.iter().filter_map(|key| client(reader, key).map(|given| (key, given))).collect();
        if wrong.is_empty() && (dialects.windows(2).any(|two| two[0] != two[1]) || clients.len() != 1) {
            wrong.push((&first, DATABASES));
        }
        let dialect = *dialects.first().unwrap_or(&Dialect::Postgres);
        let client =
            clients.first().and_then(|(key, given)| opened(reader, key, given, dialect, &|key| reader.is_table(key)));
        if let (true, None, [(key, _)]) = (wrong.is_empty(), &client, clients.as_slice()) {
            wrong.push((*key, CLIENT));
        }
        let enums: BTreeMap<Key, Choices> =
            keys.iter().filter_map(|key| reader.choices(key).map(|own| (key.clone(), own))).collect();
        let (tables, choices): (Vec<Table>, Vec<Choices>) =
            (good.iter().map(|(_, _, own)| own.clone()).collect(), enums.values().cloned().collect());
        let migration = migration(&tables, &choices, dialect);
        if wrong.is_empty() && migration.is_none() {
            wrong.push((&first, CIRCLE));
        }
        if !wrong.is_empty() {
            let others = good.iter().map(|(key, ..)| (*key, TOGETHER));
            let others = others.filter(|(key, _)| wrong.iter().all(|(own, _)| own != key));
            for (key, why) in wrong.iter().copied().chain(others) {
                let module = &reader.modules[key.file];
                let at = reader.facts[key.file].consts[&key.name].at.clone();
                report.left((module.path, module.text), at, &format!("`{}`", key.name), why);
            }
            return None;
        }
        let mut tables: Tables = good.into_iter().map(|(key, _, own)| (key.clone(), own)).collect();
        for (key, own) in &mut tables {
            named(reader, key, own);
        }
        Some(Self { tables, dialect, enums, client: client?, migration: migration? })
    }

    fn converted(&self, reader: Reader<'_, '_>, report: &mut Report) -> Made {
        let all: Vec<Vec<Part>> = (0..reader.modules.len()).map(|file| self.parts(reader, file)).collect();
        // The client and the tables stay for the statements that do.
        let is_whole = !all.iter().flatten().any(|own| matches!(own, Part::Left(..)));
        let mut texts = Vec::new();
        for (file, parts) in all.iter().enumerate() {
            let module = &reader.modules[file];
            let mut edits = Edits::default();
            let mut needs = Needs::default();
            for part in parts {
                match part {
                    Part::Left(at, why) => {
                        let line = module.text[at.clone()].lines().next().unwrap_or_default();
                        let line = line.trim_end_matches(['{', ' ']);
                        report.left((module.path, module.text), at.clone(), &format!("`{line}`"), why);
                    }
                    Part::Done(own) => self.done(reader, file, own, is_whole, &mut edits, &mut needs),
                }
            }
            self.declared(reader, file, is_whole, &mut edits, &mut needs, report);
            // Nothing says its names any more, though a type of rt may be called as one of them.
            let is_drizzle = |item: &&ModuleItem| {
                matches!(item, ModuleItem::ModuleDecl(ModuleDecl::Import(own))
                    if own.src.value.to_string_lossy().starts_with("drizzle-orm"))
            };
            for item in module.ast.body.iter().filter(is_drizzle).filter(|_| is_whole) {
                edits.remove(module.text, range(item));
            }
            if edits.is_empty() {
                continue;
            }
            let imports = self.imports(reader, file, &needs);
            texts.push(Texts { file, edits, imports });
        }
        let url = self.client.path.as_ref().map(|path| format!("sqlite:{path}"));
        Made { texts, database: Database { migration: self.migration.clone(), url } }
    }

    /// What the statements of a file need, without those of the schema.
    fn parts(&self, reader: Reader<'_, '_>, file: usize) -> Vec<Part> {
        let facts = &reader.facts[file];
        let is_schema = |at: &Range<usize>| {
            facts.consts.iter().any(|(name, own)| {
                let key = Key { file, name: name.clone() };
                own.at == *at
                    && (self.tables.contains_key(&key)
                        || self.enums.contains_key(&key)
                        || key == self.client.key
                        || is_relations(reader, &key))
            })
        };
        let items = reader.modules[file].ast.body.iter();
        let items = items
            .filter(|item| !is_schema(&range(*item)) && !matches!(item, ModuleItem::ModuleDecl(own) if is_passed(own)));
        items.filter_map(|item| self.part(reader, file, item)).collect()
    }

    fn part(&self, reader: Reader<'_, '_>, file: usize, item: &ModuleItem) -> Option<Part> {
        let mut scope = Scope::of(reader.facts, file, item);
        scope.takes_null = true;
        let writer = Writer {
            reader,
            scope,
            tables: &self.tables,
            dialect: self.dialect,
            client: &self.client.key,
            transactions: HashSet::new(),
        };
        let mut own = Found { schema: self, writer, is_async: false, changes: Vec::new(), left: None };
        own.item(item);
        match own.left {
            Some(why) => Some(Part::Left(range(item), why)),
            None if own.changes.is_empty() => None,
            None => Some(Part::Done(own.changes)),
        }
    }

    /// Writes what a statement needs.
    fn done(
        &self,
        reader: Reader<'_, '_>,
        file: usize,
        changes: &[Change],
        is_whole: bool,
        edits: &mut Edits,
        needs: &mut Needs,
    ) {
        let module = &reader.modules[file];
        for own in changes {
            match own {
                Change::Text(at, text) => {
                    needs.said += text;
                    needs.said.push(' ');
                    edits.replace(at.clone(), text.clone());
                }
                Change::Database(at) if !is_whole => {
                    needs.has_database = true;
                    edits.replace(at.clone(), BESIDE);
                }
                Change::Alias(item, key) if key.file == file && self.is_alias(reader, key, item) => {
                    edits.remove(module.text, item.clone());
                }
                Change::Database(_) | Change::Alias(..) => {}
            }
        }
    }

    /// Whether a statement is the type of the rows of a table, whose interface has its name.
    fn is_alias(&self, reader: Reader<'_, '_>, key: &Key, item: &Range<usize>) -> bool {
        reader.facts[key.file].types.get(&self.tables[key].model).is_some_and(|own| own.at == *item)
    }

    /// Changes the constants of the schema that the file has.
    fn declared(
        &self,
        reader: Reader<'_, '_>,
        file: usize,
        is_whole: bool,
        edits: &mut Edits,
        needs: &mut Needs,
        report: &mut Report,
    ) {
        let (module, facts) = (&reader.modules[file], &reader.facts[file]);
        for (key, own) in self.tables.iter().filter(|(key, _)| key.file == file) {
            let at = facts.consts[&key.name].at.clone();
            let interface = own.interface();
            let at = if is_whole { at } else { at.start..at.start };
            edits.replace(at, interface);
            report.converted(
                module.path,
                format!("`{}`, as the table `{}` and the type `{}`", key.name, own.name, own.model),
            );
        }
        if is_whole {
            let others = facts.consts.iter().filter(|(name, _)| {
                let key = Key { file, name: (*name).clone() };
                self.enums.contains_key(&key) || is_relations(reader, &key)
            });
            others.for_each(|(_, own)| edits.remove(module.text, own.at.clone()));
        }
        if is_whole && self.client.key.file == file {
            for own in drivers(reader, &self.client.key) {
                edits.remove(module.text, facts.consts[&own].at.clone());
            }
        }
        if self.client.key.file == file {
            let at = facts.consts[&self.client.key.name].at.clone();
            edits.replace(if is_whole { at } else { at.end..at.end }, self.client.opened(is_whole));
            needs.has_client = true;
            report.converted(module.path, format!("`{}`, as a database of rt", self.client.key.name));
        }
    }

    fn imports(&self, reader: Reader<'_, '_>, file: usize, needs: &Needs) -> crate::place::Imports {
        let mut out = crate::place::Imports::new();
        let mut add = |from: &str, name: String| {
            let _ = out.entry(from.to_owned()).or_default().insert(name);
        };
        let from = reader.modules[file].path;
        if needs.said.contains("${sql.in(") {
            add("rt:sql", "sql".to_owned());
        }
        for (key, own) in self.tables.iter().filter(|(key, _)| key.file != file) {
            let has_it = origin(reader.facts, file, &own.model)
                == Some(Origin::Own(Key { file: key.file, name: own.model.clone() }));
            if !has_it && crate::source::names(&needs.said).any(|name| name == own.model) {
                add(&specifier(from, reader.modules[key.file].path), format!("type {}", own.model));
            }
        }
        if needs.has_database && self.client.key.file != file {
            add(&specifier(from, reader.modules[self.client.key.file].path), BESIDE.to_owned());
        }
        if needs.has_client {
            self.client.needs(&mut out);
        }
        out
    }
}

/// What the changes of a file need from others.
#[derive(Default)]
struct Needs {
    said: String,
    has_database: bool,
    has_client: bool,
}

enum Part {
    Left(Range<usize>, Left),
    Done(Vec<Change>),
}

enum Change {
    Text(Range<usize>, String),
    /// The name of the client in a statement.
    Database(Range<usize>),
    /// A statement that may be only a name for the type of a table.
    Alias(Range<usize>, Key),
}

fn keys(file: usize, own: &Facts<'_>) -> Vec<Key> {
    let mut all: Vec<Key> = own.consts.keys().map(|name| Key { file, name: name.clone() }).collect();
    all.sort_unstable();
    all
}

/// Gives a table the name of its type: that of the program, or one that its file does not have.
fn named(reader: Reader<'_, '_>, key: &Key, table: &mut Table) {
    let facts = &reader.facts[key.file];
    let mut own: Vec<&String> = facts
        .types
        .iter()
        .filter(|(_, own)| own.is_exported && rows(reader, key.file, own.value).as_ref() == Some(key))
        .map(|(name, _)| name)
        .collect();
    own.sort_unstable();
    if let Some(name) = own.first() {
        table.model.clone_from(name);
    } else if facts.has(&table.model) {
        table.model += "Row";
    }
}

/// The table that `typeof books.$inferSelect` or `InferSelectModel<typeof books>` is the type of the rows of.
fn rows(reader: Reader<'_, '_>, file: usize, ty: &TsType) -> Option<Key> {
    let table = |own: &TsType| {
        let TsType::TsTypeQuery(own) = own else { return None };
        let TsTypeQueryExpr::TsEntityName(own) = &own.expr_name else { return None };
        Some(own.clone())
    };
    let name = match ty {
        TsType::TsTypeRef(own) => {
            let TsEntityName::Ident(name) = &own.type_name else { return None };
            let is_it = matches!(origin(reader.facts, file, &name.sym), Some(Origin::Package(package, name))
                if package == "drizzle-orm" && name == "InferSelectModel");
            let given = own.type_params.as_deref().filter(|_| is_it)?;
            let TsEntityName::Ident(name) = table(given.params.first()?)? else { return None };
            name
        }
        own => {
            let TsEntityName::TsQualifiedName(own) = table(own)? else { return None };
            let TsEntityName::Ident(name) = &own.left else { return None };
            if &*own.right.sym != "$inferSelect" {
                return None;
            }
            name.clone()
        }
    };
    reader.constant(file, &Expr::Ident(name)).filter(|key| reader.is_table(key))
}

/// Whether a constant has the relations of a table, which only the queries of Drizzle read.
fn is_relations(reader: Reader<'_, '_>, key: &Key) -> bool {
    calls(reader, key, |package, name| package == "drizzle-orm" && name == "relations").is_some()
}

/// The call that a constant is, when it is of a function of a package that `is_it` takes.
fn calls<'r>(reader: Reader<'r, '_>, key: &Key, is_it: impl Fn(&str, &str) -> bool) -> Option<&'r Expr> {
    let value = peeled(reader.facts[key.file].consts[&key.name].value);
    let Expr::Call(call) = value else { return None };
    let Callee::Expr(callee) = &call.callee else { return None };
    let Expr::Ident(name) = peeled(callee) else { return None };
    match origin(reader.facts, key.file, &name.sym) {
        Some(Origin::Package(package, name)) if is_it(&package, &name) => Some(value),
        _ => None,
    }
}

fn client<'r>(reader: Reader<'r, '_>, key: &Key) -> Option<&'r Expr> {
    calls(reader, key, |package, name| package.starts_with("drizzle-orm/") && name == "drizzle")
}

/// The visit of a statement.
struct Found<'s, 'r, 'm> {
    schema: &'s Schema,
    writer: Writer<'r, 'm>,
    is_async: bool,
    changes: Vec<Change>,
    left: Option<Left>,
}

impl Found<'_, '_, '_> {
    fn stop(&mut self, why: Left) {
        self.left.get_or_insert(why);
    }

    fn file(&self) -> usize {
        self.writer.scope.file
    }

    fn is_client(&self, expr: &Expr) -> bool {
        self.writer.reader.constant(self.file(), expr).as_ref() == Some(&self.schema.client.key)
    }

    fn is_transaction(&self, expr: &Expr) -> bool {
        matches!(peeled(expr), Expr::Ident(name) if self.writer.transactions.contains(&*name.sym))
    }

    /// Whether an expression is a query or a transaction of the database, whose changes it notes.
    fn query(&mut self, expr: &Expr, is_awaited: bool, is_read: bool) -> bool {
        let Some((root, all)) = steps(expr) else { return false };
        if all.is_empty() || !self.is_client(root) && !self.is_transaction(root) {
            return false;
        }
        if self.is_client(root) {
            self.changes.push(Change::Database(range(root)));
        }
        if let [(name, Some(given))] = all.as_slice()
            && name == "transaction"
            && let [Expr::Arrow(own)] = given.as_slice()
            && let [Pat::Ident(tx)] = own.params.as_slice()
        {
            self.writer.transactions.insert(tx.sym.to_string());
            self.expr(given[0]);
            return true;
        }
        if !is_awaited {
            self.stop(NOT_AWAITED);
            return true;
        }
        match self.writer.query(&all, is_read) {
            Ok(own) if own.ty.as_ref().is_some_and(|ty| self.is_taken(ty)) => self.stop(TAKEN),
            Ok(own) => {
                let ty = own.ty.map(|ty| format!("<{ty}>")).unwrap_or_default();
                let text = format!(".sql{ty}`{}`{}", own.text, own.end);
                self.changes.push(Change::Text(range(root).end..range(peeled(expr)).end, text));
            }
            Err(why) => self.stop(why),
        }
        true
    }

    /// Whether the name of the type of a table is of something else in the file.
    fn is_taken(&self, model: &str) -> bool {
        let Some((key, _)) = self.schema.tables.iter().find(|(_, own)| own.model == model) else { return false };
        let facts = self.writer.reader.facts;
        let is_it = Some(Origin::Own(Key { file: key.file, name: model.to_owned() }));
        key.file != self.file() && facts[self.file()].has(model) && origin(facts, self.file(), model) != is_it
    }

    fn name(&mut self, expr: &Expr) {
        let Some(name) = (if let Expr::Ident(name) = expr { Some(&*name.sym) } else { None }) else { return };
        let is_table = |key: &Key| self.schema.tables.contains_key(key) || self.schema.enums.contains_key(key);
        if self.is_client(expr)
            || self.is_transaction(expr)
            || self.writer.reader.constant(self.file(), expr).as_ref().is_some_and(is_table)
        {
            return self.stop(VALUE);
        }
        if matches!(origin(self.writer.reader.facts, self.file(), name), Some(Origin::Package(package, _)) if package.starts_with("drizzle-orm"))
        {
            self.stop(OTHER);
        }
    }

    /// Visits a function with `visit`. What an async one returns is awaited.
    fn inside(&mut self, is_async: bool, visit: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.is_async, is_async);
        visit(self);
        self.is_async = before;
    }

    /// Notes a query that an async function returns.
    fn returned(&mut self, value: &Expr) -> bool {
        let before = self.changes.len();
        let is_query =
            self.is_async && steps(value).is_some_and(|(_, all)| all.first().is_some_and(|own| own.0 != "transaction"));
        if !is_query || !self.query(value, true, true) {
            return false;
        }
        let start = range(value).start;
        self.changes.insert(before, Change::Text(start..start, "await ".to_owned()));
        true
    }
}

impl<'v> Visit<'v> for Found<'_, '_, '_> {
    fn stmt(&mut self, stmt: &'v Stmt) {
        if let Stmt::Expr(ExprStmt { expr, .. }) = stmt
            && let Expr::Await(own) = expr.as_ref()
            && self.query(&own.arg, true, false)
        {
            return;
        }
        if let Stmt::Return(own) = stmt
            && own.arg.as_deref().is_some_and(|value| self.returned(value))
        {
            return;
        }
        walk_stmt(self, stmt);
    }

    fn decl(&mut self, decl: &'v Decl) {
        if let Decl::TsTypeAlias(own) = decl
            && let Some(key) = rows(self.writer.reader, self.file(), &own.type_ann)
        {
            let facts = &self.writer.reader.facts[self.file()];
            let at = facts.types.get(&*own.id.sym).map_or_else(|| range(own.as_ref()), |own| own.at.clone());
            self.changes.push(Change::Alias(at, key.clone()));
            if key.file == self.file() && self.schema.tables[&key].model == *own.id.sym {
                return;
            }
        }
        match decl {
            Decl::Fn(own) => self.inside(own.function.is_async, |own| walk_decl(own, decl)),
            _ => walk_decl(self, decl),
        }
    }

    fn expr(&mut self, expr: &'v Expr) {
        match expr {
            Expr::Await(own) if self.query(&own.arg, true, true) => return,
            Expr::Member(_) | Expr::Call(_) if self.query(expr, false, true) => return,
            Expr::Object(own) => {
                for prop in &own.props {
                    let PropOrSpread::Prop(prop) = prop else { continue };
                    let Prop::Shorthand(name) = prop.as_ref() else { continue };
                    self.name(&Expr::Ident(name.clone()));
                }
            }
            Expr::Ident(_) => self.name(expr),
            Expr::Fn(own) => return self.inside(own.function.is_async, |own| walk_expr(own, expr)),
            Expr::Arrow(own) => {
                return self.inside(own.is_async, |visit| match own.body.as_ref() {
                    ArrowFunctionBody::Expr(body) if visit.returned(body) => {}
                    _ => walk_expr(visit, expr),
                });
            }
            _ => {}
        }
        walk_expr(self, expr);
    }

    fn ts_type(&mut self, ty: &'v TsType) {
        if let Some(key) = rows(self.writer.reader, self.file(), ty) {
            let own = &self.schema.tables[&key];
            if self.is_taken(&own.model) {
                return self.stop(TAKEN);
            }
            self.changes.push(Change::Text(range(ty), own.model.clone()));
            return;
        }
        if let TsType::TsTypeQuery(_) | TsType::TsTypeRef(_) = ty {
            let text = text_of(reader_text(&self.writer), ty);
            let first = crate::source::names(text).find(|name| *name != "typeof");
            let own = first.and_then(|name| origin(self.writer.reader.facts, self.file(), name));
            match own {
                Some(Origin::Own(key)) if self.schema.tables.contains_key(&key) => return self.stop(OTHER),
                Some(Origin::Own(key)) if key == self.schema.client.key => return self.stop(VALUE),
                Some(Origin::Package(package, _)) if package.starts_with("drizzle-orm") => return self.stop(OTHER),
                _ => {}
            }
        }
        walk_type(self, ty);
    }
}

fn reader_text<'r>(writer: &Writer<'r, '_>) -> &'r str {
    writer.reader.modules[writer.scope.file].text
}
