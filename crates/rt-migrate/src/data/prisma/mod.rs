//! The schema and the queries of Prisma as a migration and templates of `sql`. The schema is converted whole, and a
//! statement of the first level of a file with all its queries, or they stay.

mod queries;
mod schema;

use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use rtc_swc::ast::{
    ArrowFunctionBody, Decl, Expr, ExprStmt, ImportSpecifier, Lit, ModuleDecl, ModuleItem, Pat, Prop, PropOrSpread,
    Stmt, TsType,
};
use rtc_syntax::walk::{Visit, walk_decl, walk_expr, walk_stmt, walk_type};

use super::facts::{Key, Origin, facts, origin};
use super::reader::{Left, Reader, steps};
use super::sql::client::{BESIDE, Client, drivers, is_passed};
use super::sql::table::{Dialect, migration};
use super::sql::values::Scope;
use super::{Database, Made, Texts};
use crate::File;
use crate::edits::{Edits, range, text_of};
use crate::place::{Imports, specifier};
use crate::react::names::Alias;
use crate::react::values::{member, peeled};
use crate::report::Report;
use crate::source::{Read, names as words};
use crate::tidy::written;
use queries::{Query, Shape, Writer};
use schema::{Schema, Url, schema};

const OTHER: Left = "it uses something of Prisma that has no template of `sql`";
const VALUE: Left = "the program gives the client of Prisma to something else";
const NOT_AWAITED: Left = "a query is not awaited where it is written";
const TAKEN: Left = "the file has something with the name of what it needs";
const CODE: Left = "it reads the code of an error of Prisma, and those of rt are others";
const OPTIONS: Left = "a transaction has options";
const NO_CLIENT: Left = "no constant of the project is a client of Prisma alone";
const CIRCLE: Left = "two tables have keys of each other";
/// The end of the files of a schema.
pub const END: &str = ".prisma";

/// Converts the schema and the queries; nothing when the project has none that can be.
pub fn convert(schemas: &[File], modules: &[Read<'_>], alias: Option<&Alias>, report: &mut Report) -> Option<Made> {
    let first = schemas.first()?;
    let source = schemas.iter().map(|own| own.text.as_str()).collect::<Vec<_>>().join("\n");
    let facts = facts(modules, alias);
    let reader = Reader { modules, facts: &facts };
    let read = schema(&source).and_then(|schema| {
        let tables: Vec<_> = schema.models.iter().map(|own| own.table.clone()).collect();
        let enums: Vec<_> = schema.enums.iter().map(|(_, own)| own.clone()).collect();
        let migration = migration(&tables, &enums, schema.dialect).ok_or(CIRCLE)?;
        let clients = clients(reader, &schema);
        // The program is written with the first one, and the others are of its scripts.
        let home =
            clients.iter().min_by_key(|own| (modules[own.key.file].path.starts_with("prisma/"), own.key.clone()));
        let home = home.ok_or(NO_CLIENT)?.key.file;
        Ok(Prisma { reader, schema, clients, home, migration })
    });
    match read {
        Ok(own) => Some(own.converted(&first.path, report)),
        Err(why) => {
            for own in schemas {
                report.left_whole((&own.path, &own.text), why);
            }
            None
        }
    }
}

/// Whether a package is the client of Prisma, which a program may have generated in a folder of its own.
fn is_prisma(package: &str) -> bool {
    package == "@prisma/client" || package.contains("generated/prisma") || package.ends_with("/prisma/client")
}

/// The name that a name of a file has in the client of Prisma.
fn of_prisma(reader: Reader<'_, '_>, file: usize, name: &str) -> Option<String> {
    match origin(reader.facts, file, name) {
        Some(Origin::Package(package, name)) if is_prisma(&package) => Some(name),
        _ => None,
    }
}

/// The constants that are a client: `new PrismaClient(…)`, or the one that a global variable has already.
fn clients(reader: Reader<'_, '_>, schema: &Schema) -> Vec<Client> {
    let is_made = |file: usize, value: &Expr| {
        let value = match peeled(value) {
            Expr::Bin(own) => peeled(&own.right),
            own => own,
        };
        let Expr::New(own) = value else { return false };
        let Expr::Ident(name) = peeled(&own.callee) else { return false };
        of_prisma(reader, file, &name.sym).as_deref() == Some("PrismaClient")
    };
    let mut keys: Vec<Key> = Vec::new();
    for (file, facts) in reader.facts.iter().enumerate() {
        let own = facts.consts.iter().filter(|(_, own)| is_made(file, own.value));
        keys.extend(own.map(|(name, _)| Key { file, name: name.clone() }));
    }
    keys.sort_unstable();
    keys.iter().map(|key| opened(key, schema)).collect()
}

/// How rt opens the database of the schema. A path of SQLite starts in the folder of the schema, which the new project
/// does not have.
fn opened(key: &Key, schema: &Schema) -> Client {
    let is_file = schema.dialect == Dialect::Sqlite;
    match &schema.url {
        Url::Environment(name) if is_file => {
            let address = format!("env.require({name:?}).replace(\"file:\", \"\")");
            Client::of(key, schema.dialect, &address, true, Some("app.db".to_owned()))
        }
        Url::Environment(name) => Client::of(key, schema.dialect, &format!("env.require({name:?})"), true, None),
        Url::Written(own) => {
            // `../data/app.db` is `data/app.db` from the project.
            let path = own.trim_start_matches("./");
            let path = path.strip_prefix("../").filter(|_| is_file).unwrap_or(path).to_owned();
            Client::of(key, schema.dialect, &format!("{path:?}"), false, is_file.then_some(path))
        }
    }
}

/// What a name of a file is for the client of Prisma.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Named {
    /// The place of a client in the list of them.
    Client(usize),
    Transaction,
    /// Something that the package of the client has.
    Package,
    Other,
}

/// The names of a statement.
struct Names<'r, 'm> {
    reader: Reader<'r, 'm>,
    file: usize,
    schema: &'r Schema,
    clients: &'r [Client],
    transactions: HashSet<String>,
}

impl Names<'_, '_> {
    fn named(&self, name: &str) -> Named {
        if self.transactions.contains(name) {
            return Named::Transaction;
        }
        match origin(self.reader.facts, self.file, name) {
            Some(Origin::Own(key)) => {
                self.clients.iter().position(|own| own.key == key).map_or(Named::Other, Named::Client)
            }
            Some(Origin::Package(package, _)) if is_prisma(&package) => Named::Package,
            _ => Named::Other,
        }
    }

    /// The text that `Role.ADMIN` is.
    fn choice(&self, own: &Expr, value: &str) -> Option<String> {
        let Expr::Ident(name) = peeled(own) else { return None };
        let name = of_prisma(self.reader, self.file, &name.sym)?;
        let (_, choices) = self.schema.enums.iter().find(|(own, _)| *own == name)?;
        choices.values.iter().any(|own| own == value).then(|| format!("{value:?}"))
    }
}

struct Prisma<'r, 'm> {
    reader: Reader<'r, 'm>,
    schema: Schema,
    clients: Vec<Client>,
    /// The file that has the types of the models: the one of the first client.
    home: usize,
    migration: String,
}

enum Part {
    Left(Range<usize>, Left),
    Done(Vec<Change>),
}

enum Change {
    Text(Range<usize>, String),
    /// The name of a client in a statement.
    Client(Range<usize>, usize),
    /// A query in the place of an expression: the name of its database goes between two texts.
    Query {
        at: Range<usize>,
        root: Range<usize>,
        client: Option<usize>,
        before: &'static str,
        after: String,
    },
    /// A type that the statement needs.
    Type(String),
}

/// What the changes of a file need from others.
#[derive(Default)]
struct Needs {
    has_list: bool,
    types: BTreeSet<String>,
    /// The clients whose database of rt is beside them.
    beside: BTreeSet<usize>,
}

impl Prisma<'_, '_> {
    fn converted(&self, path: &str, report: &mut Report) -> Made {
        let modules = self.reader.modules;
        let all: Vec<Vec<Part>> = (0..modules.len()).map(|file| self.parts(file)).collect();
        // The clients stay for the statements that do.
        let is_whole = !all.iter().flatten().any(|own| matches!(own, Part::Left(..)));
        for own in &self.schema.models {
            let table = &own.table;
            report.converted(path, format!("`{}`, as the table `{}`", table.model, table.name));
        }
        let mut used: BTreeSet<String> = BTreeSet::new();
        let mut texts = Vec::new();
        for (file, parts) in all.iter().enumerate() {
            let module = &modules[file];
            let mut edits = Edits::default();
            let mut needs = Needs::default();
            let mut has_left = false;
            for part in parts {
                match part {
                    Part::Left(at, why) => {
                        has_left = true;
                        let line = module.text[at.clone()].lines().next().unwrap_or_default();
                        let line = line.trim_end_matches(['{', ' ']);
                        report.left((module.path, module.text), at.clone(), &format!("`{line}`"), why);
                    }
                    Part::Done(own) => self.done(file, own, is_whole, &mut edits, &mut needs),
                }
            }
            let mut imports = self.imported((file, has_left), is_whole, &mut edits, &mut needs);
            self.opened(file, is_whole, &mut edits, &mut imports, report);
            self.needed(file, &needs, &mut imports);
            used.extend(needs.types);
            texts.push(Texts { file, edits, imports });
        }
        let types = self.types(&used);
        if let Some(own) = texts.iter_mut().find(|own| own.file == self.home) {
            let first = self.clients.iter().find(|own| own.key.file == self.home);
            let at = first.map_or(0, |own| self.reader.facts[self.home].consts[&own.key.name].at.start);
            own.edits.replace(at..at, types);
        }
        texts.retain(|own| !own.edits.is_empty());
        let path = self.clients.iter().find(|own| own.key.file == self.home).and_then(|own| own.path.as_ref());
        let url = path.map(|path| format!("sqlite:{path}"));
        Made { texts, database: Database { migration: self.migration.clone(), url } }
    }

    /// The types of the models and of the enums that the program names.
    fn types(&self, used: &BTreeSet<String>) -> String {
        let models = self.schema.models.iter().filter(|own| used.contains(&own.table.model));
        let models = models.map(|own| own.table.interface() + "\n");
        let enums = self.schema.enums.iter().filter(|(name, _)| used.contains(name)).map(|(name, own)| {
            let values: Vec<String> = own.values.iter().map(|value| format!("{value:?}")).collect();
            format!("export type {name} = {};\n\n", values.join(" | "))
        });
        enums.chain(models).collect()
    }

    /// Whether the type `name` of the client can be one of rt.
    fn is_type(&self, name: &str) -> bool {
        let is_alike = |model: &schema::Model| model.table.columns.iter().all(|own| own.is_alike(self.schema.dialect));
        self.schema.enums.iter().any(|(own, _)| own == name)
            || self.schema.models.iter().any(|own| own.table.model == name && is_alike(own))
    }

    /// What the statements of a file need, without those that make its client.
    fn parts(&self, file: usize) -> Vec<Part> {
        let module = &self.reader.modules[file];
        let own = self.of_clients(file);
        let items = module.ast.body.iter().filter(|item| !own.contains(&range(*item)));
        items.filter_map(|item| self.part(file, item)).collect()
    }

    fn part(&self, file: usize, item: &ModuleItem) -> Option<Part> {
        if let ModuleItem::ModuleDecl(own) = item {
            let source = match own {
                ModuleDecl::ExportNamed(own) => own.src.as_ref(),
                ModuleDecl::ExportAll(own) => Some(&own.src),
                _ => None,
            };
            if source.is_some_and(|own| is_prisma(&own.value.to_string_lossy())) {
                return Some(Part::Left(range(item), OTHER));
            }
            if is_passed(own) {
                return None;
            }
        }
        let reader = self.reader;
        let mut scope = Scope::of(reader.facts, file, item);
        scope.takes_null = true;
        let strict = Scope::of(reader.facts, file, item);
        let (schema, clients) = (&self.schema, self.clients.as_slice());
        let names = Names { reader, file, schema, clients, transactions: HashSet::new() };
        let writer = Writer { reader, scope, strict, schema, names };
        let mut own = Found { prisma: self, writer, is_async: false, changes: Vec::new(), left: None };
        own.item(item);
        match own.left {
            Some(why) => Some(Part::Left(range(item), why)),
            None if own.changes.is_empty() => None,
            None => Some(Part::Done(own.changes)),
        }
    }

    /// The statements of a file that make its clients, keep them in a global variable or connect them.
    fn of_clients(&self, file: usize) -> Vec<Range<usize>> {
        let (module, facts) = (&self.reader.modules[file], &self.reader.facts[file]);
        let mut out = Vec::new();
        for own in self.clients.iter().filter(|own| own.key.file == file) {
            let at = &facts.consts[&own.key.name].at;
            out.push(at.clone());
            out.extend(drivers(self.reader, &own.key).iter().map(|name| facts.consts[name].at.clone()));
            let said: HashSet<&str> = words(&module.text[at.clone()]).collect();
            let is_global = |value: &Expr| {
                let value = text_of(module.text, value);
                value.starts_with("globalThis") || value.starts_with("global as")
            };
            let globals =
                facts.consts.iter().filter(|(name, own)| said.contains(name.as_str()) && is_global(own.value));
            for (name, global) in globals {
                // `if (…) globalForPrisma.prisma = prisma;`
                let keeps = |item: &&ModuleItem| {
                    let all: HashSet<&str> = words(text_of(module.text, *item)).collect();
                    let is_it = matches!(item, ModuleItem::Stmt(Stmt::If(_) | Stmt::Expr(_)));
                    is_it && all.contains(name.as_str()) && all.contains(own.key.name.as_str())
                };
                out.push(global.at.clone());
                out.extend(module.ast.body.iter().filter(keeps).map(range));
            }
        }
        out
    }

    /// Writes what a statement needs.
    fn done(&self, file: usize, changes: &[Change], is_whole: bool, edits: &mut Edits, needs: &mut Needs) {
        let text = self.reader.modules[file].text;
        for own in changes {
            match own {
                Change::Text(at, text) => edits.replace(at.clone(), text.clone()),
                Change::Client(at, client) if !is_whole => {
                    needs.beside.insert(*client);
                    edits.replace(at.clone(), BESIDE);
                }
                Change::Client(..) => {}
                Change::Query { at, root, client, before, after } => {
                    needs.has_list |= after.contains("${sql.in(");
                    let beside = client.filter(|_| !is_whole);
                    needs.beside.extend(beside);
                    let root = if beside.is_some() { BESIDE } else { &text[root.clone()] };
                    edits.replace(at.clone(), format!("{before}{root}{after}"));
                }
                Change::Type(name) => drop(needs.types.insert(name.clone())),
            }
        }
    }

    /// Changes the imports of the client of Prisma by those of the types of rt. `has_left` says whether a statement of
    /// the file stays, with the names that it needs.
    fn imported(
        &self,
        (file, has_left): (usize, bool),
        is_whole: bool,
        edits: &mut Edits,
        needs: &mut Needs,
    ) -> Imports {
        let module = &self.reader.modules[file];
        let mut imports = Imports::new();
        let has_client = has_left || !is_whole && self.clients.iter().any(|own| own.key.file == file);
        for item in &module.ast.body {
            let ModuleItem::ModuleDecl(ModuleDecl::Import(own)) = item else { continue };
            if !is_prisma(&own.src.value.to_string_lossy()) {
                continue;
            }
            let mut kept = Vec::new();
            for specifier in &own.specifiers {
                let name = match specifier {
                    ImportSpecifier::Named(named) => of_prisma(self.reader, file, &named.local.sym),
                    _ => None,
                };
                let is_enum = |name: &String| self.schema.enums.iter().any(|(own, _)| own == name);
                let ty = name.clone().filter(|name| self.is_type(name) && !(has_left && is_enum(name)));
                let (ImportSpecifier::Named(named), Some(name)) = (specifier, ty) else {
                    if has_left || has_client && name.as_deref() == Some("PrismaClient") {
                        kept.push(written(module.text, specifier));
                    }
                    continue;
                };
                // A value of an enum is a text now, and only its type may need it.
                if !needs.types.contains(&name) && !self.names_type(file, &named.local.sym) {
                    continue;
                }
                let is_same = *named.local.sym == *name;
                needs.types.insert(name.clone());
                if file != self.home || !is_same {
                    let own = if is_same { name } else { format!("{name} as {}", named.local.sym) };
                    self.add_type(file, format!("type {own}"), &mut imports);
                }
            }
            if kept.is_empty() {
                edits.remove(module.text, range(item));
            } else if kept.len() < own.specifiers.len() && kept.iter().all(|own| !own.starts_with('*')) {
                let word = if own.type_only { "import type" } else { "import" };
                let source = text_of(module.text, own.src.as_ref());
                edits.replace(range(item), format!("{word} {{ {} }} from {source};", kept.join(", ")));
            }
        }
        imports
    }

    /// Whether a type of the file has the name `name`.
    fn names_type(&self, file: usize, name: &str) -> bool {
        struct Types<'n>(&'n str, bool);
        impl<'v> Visit<'v> for Types<'_> {
            fn ts_type(&mut self, ty: &'v TsType) {
                self.1 |= first_name(ty).is_some_and(|own| own == self.0);
                walk_type(self, ty);
            }
        }
        let mut found = Types(name, false);
        self.reader.modules[file].ast.body.iter().for_each(|item| found.item(item));
        found.1
    }

    /// Adds an import of the file that has the types.
    fn add_type(&self, file: usize, name: String, imports: &mut Imports) {
        let from = specifier(self.reader.modules[file].path, self.reader.modules[self.home].path);
        imports.entry(from).or_default().insert(name);
    }

    /// Changes the statements that make the clients of a file.
    fn opened(&self, file: usize, is_whole: bool, edits: &mut Edits, imports: &mut Imports, report: &mut Report) {
        let (module, facts) = (&self.reader.modules[file], &self.reader.facts[file]);
        let own: Vec<&Client> = self.clients.iter().filter(|own| own.key.file == file).collect();
        for client in &own {
            let at = facts.consts[&client.key.name].at.clone();
            edits.replace(if is_whole { at } else { at.end..at.end }, client.opened(is_whole));
            client.needs(imports);
            report.converted(module.path, format!("`{}`, as a database of rt", client.key.name));
        }
        if is_whole {
            let clients: Vec<Range<usize>> = own.iter().map(|own| facts.consts[&own.key.name].at.clone()).collect();
            let others = self.of_clients(file).into_iter().filter(|at| !clients.contains(at));
            others.for_each(|at| edits.remove(module.text, at));
        }
    }

    fn needed(&self, file: usize, needs: &Needs, imports: &mut Imports) {
        if needs.has_list {
            imports.entry("rt:sql".to_owned()).or_default().insert("sql".to_owned());
        }
        for name in needs.types.iter().filter(|_| file != self.home) {
            // The file may have it already with the name of its import.
            let has_it = of_prisma(self.reader, file, name).as_ref() == Some(name);
            if !has_it && !self.reader.facts[file].has(name) {
                let is_there = imports.values().flatten().any(|own| own.starts_with(&format!("type {name} as ")));
                if !is_there {
                    self.add_type(file, format!("type {name}"), imports);
                }
            }
        }
        for client in needs.beside.iter().map(|at| &self.clients[*at]).filter(|own| own.key.file != file) {
            let from = specifier(self.reader.modules[file].path, self.reader.modules[client.key.file].path);
            imports.entry(from).or_default().insert(BESIDE.to_owned());
        }
    }
}

/// The first name of a type, such as `Prisma` of `Prisma.BookWhereInput`.
fn first_name(ty: &TsType) -> Option<String> {
    use rtc_swc::ast::{TsEntityName, TsTypeQueryExpr};
    let mut own = match ty {
        TsType::TsTypeRef(own) => &own.type_name,
        TsType::TsTypeQuery(own) => match &own.expr_name {
            TsTypeQueryExpr::TsEntityName(own) => own,
            TsTypeQueryExpr::Import(_) => return None,
        },
        _ => return None,
    };
    loop {
        match own {
            TsEntityName::Ident(name) => return Some(name.sym.to_string()),
            TsEntityName::TsQualifiedName(two) => own = &two.left,
        }
    }
}

/// Whether an expression may end in `?? null` without brackets: it is all that its statement gives.
fn is_alone(text: &str, at: &Range<usize>) -> bool {
    let (before, after) = (text[..at.start].trim_end(), text[at.end..].trim_start());
    let is_first =
        before.ends_with("return") || before.ends_with('=') && !before.ends_with("==") && !before.ends_with("!=");
    is_first && after.starts_with(';')
}

/// Whether a text is the code of an error of Prisma, such as `P2002`.
fn is_code(text: &str) -> bool {
    text.strip_prefix('P').is_some_and(|own| own.len() == 4 && own.chars().all(|c| c.is_ascii_digit()))
}

/// The visit of a statement.
struct Found<'s, 'r, 'm> {
    prisma: &'s Prisma<'r, 'm>,
    writer: Writer<'s, 'm>,
    is_async: bool,
    changes: Vec<Change>,
    left: Option<Left>,
}

impl Found<'_, '_, '_> {
    fn stop(&mut self, why: Left) {
        self.left.get_or_insert(why);
    }

    fn named(&self, expr: &Expr) -> Named {
        if let Expr::Ident(name) = peeled(expr) { self.writer.names.named(&name.sym) } else { Named::Other }
    }

    /// Whether an expression is a query or a transaction of a client, whose changes it notes. The query goes in the
    /// place of `at`, which has the `await` too.
    fn query(&mut self, expr: &Expr, at: &Range<usize>, is_awaited: bool, is_read: bool) -> bool {
        let Some((root, all)) = steps(expr) else { return false };
        let client = match self.named(root) {
            _ if all.is_empty() => return false,
            Named::Client(own) => Some(own),
            Named::Transaction => None,
            _ => return false,
        };
        let text = self.writer.reader.modules[self.writer.scope.file].text;
        match all.as_slice() {
            [(name, Some(given))] if name == "$transaction" => {
                self.transaction(root, client, given);
            }
            [(name, Some(given))] if name == "$disconnect" && given.is_empty() => {
                self.changes.extend(client.map(|own| Change::Client(range(root), own)));
                self.changes.push(Change::Text(range(root).end..range(peeled(expr)).end, ".close()".to_owned()));
            }
            [(model, None), (method, Some(given))] if is_awaited => {
                match self.writer.query(model, method, given, is_read) {
                    Ok(own) if own.ty.as_ref().is_some_and(|ty| self.is_taken(ty)) => self.stop(TAKEN),
                    Ok(own) => self.changed(own, at.clone(), range(root), client, is_alone(text, at)),
                    Err(why) => self.stop(why),
                }
            }
            [_, (_, Some(_))] => self.stop(NOT_AWAITED),
            _ => self.stop(OTHER),
        }
        true
    }

    /// `client.$transaction(async (tx) => …)`.
    fn transaction(&mut self, root: &Expr, client: Option<usize>, given: &[&Expr]) {
        let [own] = given else { return self.stop(if given.is_empty() { OTHER } else { OPTIONS }) };
        let Expr::Arrow(arrow) = own else { return self.stop(OTHER) };
        let [Pat::Ident(tx)] = arrow.params.as_slice() else { return self.stop(OTHER) };
        self.changes.extend(client.map(|own| Change::Client(range(root), own)));
        let between = range(root).end..range(*own).start;
        let text = self.writer.reader.modules[self.writer.scope.file].text[between.clone()].replacen('$', "", 1);
        self.changes.push(Change::Text(between, text));
        self.writer.names.transactions.insert(tx.sym.to_string());
        self.expr(own);
    }

    /// Notes a query.
    fn changed(&mut self, own: Query, at: Range<usize>, root: Range<usize>, client: Option<usize>, is_alone: bool) {
        let ty = own.ty.as_ref().map(|ty| format!("<{ty}>")).unwrap_or_default();
        if let Some(name) = own.ty.filter(|name| self.prisma.schema.models.iter().any(|own| own.table.model == *name)) {
            self.changes.push(Change::Type(name));
        }
        let sql = format!(".sql{ty}`{}`", own.text);
        let (before, end) = match (own.shape, is_alone) {
            (Shape::Rows, _) => ("await ", ""),
            (Shape::One, _) => ("await ", ".one()"),
            (Shape::Maybe, true) => ("(await ", ".maybeOne()) ?? null"),
            (Shape::Maybe, false) => ("((await ", ".maybeOne()) ?? null)"),
            (Shape::Count, _) => ("(await ", ".one()).count"),
            (Shape::Changed, true) => ("{ count: Number((await ", ".exec()).rowsAffected) }"),
            (Shape::Changed, false) => ("({ count: Number((await ", ".exec()).rowsAffected) })"),
        };
        self.changes.push(Change::Query { at, root, client, before, after: format!("{sql}{end}") });
    }

    /// Whether the name of the type of a model is of something else in the file, or in the one of the types.
    fn is_taken(&self, model: &str) -> bool {
        let reader = self.writer.reader;
        let is_other = |file: usize| {
            reader.facts[file].has(model) && of_prisma(reader, file, model).is_none_or(|name| name != model)
        };
        is_other(self.writer.scope.file) || is_other(self.prisma.home)
    }

    /// Visits a function with `visit`. What an async one returns is awaited.
    fn inside(&mut self, is_async: bool, visit: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.is_async, is_async);
        visit(self);
        self.is_async = before;
    }

    /// Notes a query that an async function returns.
    fn returned(&mut self, value: &Expr) -> bool {
        let is_query = self.is_async && steps(value).is_some_and(|(_, all)| all.len() == 2);
        is_query && self.query(value, &range(value), true, true)
    }
}

impl<'v> Visit<'v> for Found<'_, '_, '_> {
    fn stmt(&mut self, stmt: &'v Stmt) {
        if let Stmt::Expr(ExprStmt { expr, .. }) = stmt
            && let Expr::Await(own) = expr.as_ref()
            && self.query(&own.arg, &range(expr.as_ref()), true, false)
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
        match decl {
            Decl::Fn(own) => self.inside(own.function.is_async, |own| walk_decl(own, decl)),
            _ => walk_decl(self, decl),
        }
    }

    fn expr(&mut self, expr: &'v Expr) {
        if let Some(text) = member(expr).and_then(|(own, name)| self.writer.names.choice(own, &name)) {
            return self.changes.push(Change::Text(range(expr), text));
        }
        match expr {
            Expr::Await(own) if self.query(&own.arg, &range(expr), true, true) => return,
            Expr::Member(_) | Expr::Call(_) if self.query(expr, &range(expr), false, true) => return,
            Expr::Lit(Lit::Str(own)) if is_code(&own.value.to_string_lossy()) => return self.stop(CODE),
            Expr::Object(own) => {
                for prop in &own.props {
                    let PropOrSpread::Prop(prop) = prop else { continue };
                    let Prop::Shorthand(name) = prop.as_ref() else { continue };
                    self.expr_name(&name.sym);
                }
            }
            Expr::Ident(name) => self.expr_name(&name.sym),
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
        if let Some(name) = first_name(ty) {
            let file = self.writer.scope.file;
            let is_whole = text_of(self.writer.reader.modules[file].text, ty) == name;
            match (self.writer.names.named(&name), of_prisma(self.writer.reader, file, &name)) {
                (Named::Client(_) | Named::Transaction, _) => return self.stop(VALUE),
                (_, Some(own)) if !is_whole || !self.prisma.is_type(&own) => return self.stop(OTHER),
                (_, Some(own)) => self.changes.push(Change::Type(own)),
                _ => {}
            }
        }
        walk_type(self, ty);
    }
}

impl Found<'_, '_, '_> {
    /// A name where no query is.
    fn expr_name(&mut self, name: &str) {
        match self.writer.names.named(name) {
            Named::Client(_) | Named::Transaction => self.stop(VALUE),
            Named::Package => self.stop(OTHER),
            Named::Other => {}
        }
    }
}
