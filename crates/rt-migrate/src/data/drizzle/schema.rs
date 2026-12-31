//! The tables that a program declares with Drizzle.

use rtc_swc::ast::{ArrowFunctionBody, Callee, Expr, Lit, Pat};

use crate::data::facts::{Key, Origin, origin};
use crate::data::reader::{Left, Reader, literal, properties};
use crate::data::sql::table::{Choices, Column, Dialect, Foreign, Kind, Named, Table, text};
use crate::react::values::{arguments, member, method, peeled};

const NOT_WRITTEN: Left = "a part of the table is not written there";
const TYPE: Left = "a column has a type or a default that rt does not have in SQL";
const EXTRA: Left = "the table has a constraint that is not one of columns";

/// The modules of Drizzle that declare tables.
const CORES: [(&str, Dialect); 3] = [
    ("drizzle-orm/pg-core", Dialect::Postgres),
    ("drizzle-orm/mysql-core", Dialect::Mysql),
    ("drizzle-orm/sqlite-core", Dialect::Sqlite),
];

/// The property `name` of an object of options.
fn option<'e>(given: Option<&&'e Expr>, name: &str) -> Option<&'e Expr> {
    let Expr::Object(own) = peeled(given?) else { return None };
    properties(own)?.into_iter().find(|(own, _)| own == name).map(|(_, value)| value)
}

fn is_true(expr: Option<&Expr>) -> bool {
    matches!(expr, Some(Expr::Lit(Lit::Bool(own))) if own.value)
}

/// What a function without statements gives: `(t) => [ … ]`.
fn given(expr: &Expr) -> Option<&Expr> {
    let Expr::Arrow(own) = peeled(expr) else { return None };
    if let ArrowFunctionBody::Expr(body) = own.body.as_ref() { Some(peeled(body)) } else { None }
}

/// The methods of a chain with their arguments.
type Calls<'e> = Vec<(String, Vec<&'e Expr>)>;

/// The calls of a chain, from the first one, which is a function.
fn chain(expr: &Expr) -> Option<(&Expr, Calls<'_>)> {
    let expr = peeled(expr);
    if let Some((object, name, given)) = method(expr)
        && let Some((first, mut calls)) = chain(object)
    {
        calls.push((name, given));
        return Some((first, calls));
    }
    matches!(expr, Expr::Call(_)).then_some((expr, Vec::new()))
}

/// The type of a column by its function and its options.
fn kind(dialect: Dialect, name: &str, options: Option<&&Expr>) -> Option<(Kind, String)> {
    let mode = option(options, "mode").and_then(literal);
    if let Some(own) = sized(dialect, name, mode.as_deref(), options) {
        return Some(own);
    }
    let is_number = mode.as_deref() == Some("number");
    let (kind, sql) = match (dialect, name) {
        (_, "text") if option(options, "enum").is_some() || mode.as_deref() == Some("json") => (Kind::Other, "text"),
        (_, "text") => (Kind::Text, "text"),
        (Dialect::Sqlite, "integer") => match mode.as_deref() {
            None | Some("number") => (Kind::Integer, "integer"),
            Some("boolean") => (Kind::Boolean, "integer"),
            _ => (Kind::Other, "integer"),
        },
        (_, "real") => (Kind::Float, "real"),
        (Dialect::Sqlite, _) => return None,
        (_, "boolean") => (Kind::Boolean, "boolean"),
        (_, "smallint") => (Kind::Integer, "smallint"),
        (_, "bigint") if is_number => (Kind::Integer, "bigint"),
        (_, "date") => (Kind::Other, "date"),
        (_, "json") => (Kind::Other, "json"),
        (Dialect::Mysql, "int") => (Kind::Integer, "int"),
        (Dialect::Mysql, "double") => (Kind::Float, "double"),
        (Dialect::Mysql, "timestamp") => (Kind::Other, "timestamp"),
        (Dialect::Mysql, "datetime") => (Kind::Other, "datetime"),
        (Dialect::Mysql, _) => return None,
        (_, "integer") => (Kind::Integer, "integer"),
        (_, "serial") => (Kind::Integer, "serial"),
        (_, "bigserial") if is_number => (Kind::Integer, "bigserial"),
        (_, "doublePrecision") => (Kind::Float, "double precision"),
        (_, "uuid") => (Kind::Text, "uuid"),
        (_, "jsonb") => (Kind::Other, "jsonb"),
        _ => return None,
    };
    Some((kind, sql.to_owned()))
}

/// The types with a length or a precision between brackets.
fn sized(dialect: Dialect, name: &str, mode: Option<&str>, options: Option<&&Expr>) -> Option<(Kind, String)> {
    let number = |name: &str| {
        let Some(Expr::Lit(Lit::Num(own))) = option(options, name) else { return None };
        Some(own.value)
    };
    let within = |own: Option<f64>| own.map(|own| format!("({own})")).unwrap_or_default();
    Some(match (dialect, name) {
        (Dialect::Postgres | Dialect::Mysql, "varchar" | "char") => {
            // The texts of `enum` are the type of the column in the program.
            let kind = if option(options, "enum").is_some() { Kind::Other } else { Kind::Text };
            (kind, format!("{name}{}", within(number("length"))))
        }
        (Dialect::Postgres, "numeric" | "decimal") => {
            let sql = match (number("precision"), number("scale")) {
                (Some(precision), Some(scale)) => format!("numeric({precision}, {scale})"),
                (precision, _) => format!("numeric{}", within(precision)),
            };
            (if mode.is_none_or(|own| own == "string") { Kind::Digits } else { Kind::Other }, sql)
        }
        (Dialect::Postgres, "timestamp") => {
            let has_zone = is_true(option(options, "withTimezone"));
            let zone = if has_zone { " with time zone" } else { "" };
            let is_date = mode.is_none_or(|own| own == "date");
            let kind = if is_date { Kind::Moment { has_zone } } else { Kind::Other };
            (kind, format!("timestamp{}{zone}", within(number("precision"))))
        }
        _ => return None,
    })
}

/// A column with what only the table can have.
struct Read1<'e> {
    column: Column,
    is_primary: bool,
    /// The name of its unique constraint, or an empty one for that of the library.
    unique: Option<String>,
    references: Option<(&'e Expr, String)>,
}

impl<'r> Reader<'r, '_> {
    /// What an expression names in a module of tables, with its database.
    fn function(&self, file: usize, expr: &Expr) -> Option<(Dialect, String)> {
        let Expr::Ident(name) = peeled(expr) else { return None };
        let Some(Origin::Package(package, name)) = origin(self.facts, file, &name.sym) else { return None };
        CORES.iter().find(|(core, _)| *core == package).map(|(_, dialect)| (*dialect, name))
    }

    fn value(&self, key: &Key) -> &'r Expr {
        self.facts[key.file].consts[&key.name].value
    }

    /// The function that makes a constant, with its arguments: a table or an enum.
    pub fn made(&self, key: &Key) -> Option<(Dialect, String, Vec<&'r Expr>)> {
        let Expr::Call(call) = peeled(self.value(key)) else { return None };
        let Callee::Expr(callee) = &call.callee else { return None };
        let (dialect, name) = self.function(key.file, callee)?;
        Some((dialect, name, arguments(call)?))
    }

    /// Whether a constant is a table.
    pub fn is_table(&self, key: &Key) -> bool {
        self.made(key).is_some_and(|(_, name, _)| ["pgTable", "mysqlTable", "sqliteTable"].contains(&name.as_str()))
    }

    /// The enum that a constant is.
    pub fn choices(&self, key: &Key) -> Option<Choices> {
        let (_, _, given) = self.made(key).filter(|(_, name, _)| name == "pgEnum")?;
        let [own, Expr::Array(list)] = given.as_slice() else { return None };
        let values = list.elems.iter().map(|own| literal(&own.as_ref()?.expr)).collect::<Option<_>>()?;
        Some(Choices { name: literal(own)?, values })
    }

    /// The table that a constant is.
    pub fn table(&self, key: &Key) -> Result<(Dialect, Table), Left> {
        let (dialect, _, given_args) = self.made(key).ok_or(NOT_WRITTEN)?;
        let [name, Expr::Object(fields), rest @ ..] = given_args.as_slice() else { return Err(NOT_WRITTEN) };
        let name = literal(name).ok_or(NOT_WRITTEN)?;
        let mut table = Table { model: model(&key.name), name, ..Table::default() };
        for (field, value) in properties(fields).ok_or(NOT_WRITTEN)? {
            let own = self.column(key.file, dialect, &field, value)?;
            let at = table.columns.len();
            if own.is_primary {
                table.primary.push(at);
            }
            if let Some(name) = own.unique {
                let name = if name.is_empty() { format!("{}_{}_unique", table.name, own.column.name) } else { name };
                table.uniques.push(Named { name, columns: vec![at] });
            }
            if let Some((to, actions)) = own.references {
                let (other, column) = self.referred(key.file, to)?;
                let name = format!("{}_{}_{other}_{column}_fk", table.name, own.column.name);
                let own = Named { name, columns: vec![at] };
                table.foreign.push(Foreign { own, table: other, columns: vec![column], actions });
            }
            table.columns.push(own.column);
        }
        match rest {
            [] => {}
            [more] => self.extra(key.file, more, &mut table)?,
            _ => return Err(NOT_WRITTEN),
        }
        // Drizzle has the unique constraints of these two as indexes.
        table.has_unique_indexes = dialect == Dialect::Sqlite;
        Ok((dialect, table))
    }

    /// The table and the column of `() => authors.id`, by their names in the database.
    fn referred(&self, file: usize, to: &Expr) -> Result<(String, String), Left> {
        let (table, field) = given(to).and_then(member).ok_or(NOT_WRITTEN)?;
        let key = self.constant(file, table).filter(|key| self.is_table(key)).ok_or(NOT_WRITTEN)?;
        let (_, _, given_args) = self.made(&key).ok_or(NOT_WRITTEN)?;
        let [name, Expr::Object(fields), ..] = given_args.as_slice() else { return Err(NOT_WRITTEN) };
        let fields = properties(fields).ok_or(NOT_WRITTEN)?;
        let (_, value) = fields.into_iter().find(|(own, _)| *own == field).ok_or(NOT_WRITTEN)?;
        let (first, _) = chain(value).ok_or(NOT_WRITTEN)?;
        let Expr::Call(first) = first else { return Err(NOT_WRITTEN) };
        let column = first.args.first().and_then(|own| literal(&own.expr)).unwrap_or(field);
        Ok((literal(name).ok_or(NOT_WRITTEN)?, column))
    }

    fn column<'e>(&self, file: usize, dialect: Dialect, field: &str, value: &'e Expr) -> Result<Read1<'e>, Left> {
        let (first, calls) = chain(value).ok_or(NOT_WRITTEN)?;
        let Expr::Call(call) = first else { return Err(NOT_WRITTEN) };
        let Callee::Expr(callee) = &call.callee else { return Err(NOT_WRITTEN) };
        let given = arguments(call).ok_or(NOT_WRITTEN)?;
        let name = given.first().and_then(|own| literal(own));
        let options = if name.is_some() { given.get(1) } else { given.first() };
        let (kind, sql) = if let Some((_, function)) = self.function(file, callee) {
            kind(dialect, &function, options).ok_or(TYPE)?
        } else {
            let choices = self.constant(file, callee).and_then(|key| self.choices(&key)).ok_or(TYPE)?;
            (Kind::Choice(choices.values), dialect.quoted(&choices.name))
        };
        let is_serial = sql.ends_with("serial");
        let name = name.unwrap_or_else(|| field.to_owned());
        let column = Column { field: field.to_owned(), name, kind, sql, is_required: is_serial, default: None };
        let mut out = Read1 { column, is_primary: false, unique: None, references: None };
        for (name, given) in calls {
            self.with(file, dialect, &mut out, &name, &given)?;
        }
        Ok(out)
    }

    /// Adds a call of the chain of a column.
    fn with<'e>(
        &self,
        file: usize,
        dialect: Dialect,
        out: &mut Read1<'e>,
        name: &str,
        given: &[&'e Expr],
    ) -> Result<(), Left> {
        match (name, given) {
            ("notNull", []) => out.column.is_required = true,
            ("primaryKey", _) => {
                out.is_primary = true;
                out.column.is_required = true;
                if is_true(option(given.first(), "autoIncrement")) {
                    out.column.sql += " primary key autoincrement";
                }
            }
            ("autoincrement", []) => out.column.sql += " auto_increment",
            ("unique", []) => out.unique = Some(String::new()),
            ("unique", [name]) => out.unique = Some(literal(name).ok_or(NOT_WRITTEN)?),
            ("defaultNow", []) => out.column.default = Some("now()".to_owned()),
            ("defaultRandom", []) => out.column.default = Some("gen_random_uuid()".to_owned()),
            ("default", [value]) => {
                let own = self.default(file, value, dialect, &out.column.kind);
                out.column.default = Some(own.ok_or(TYPE)?);
            }
            ("references", [to]) => out.references = Some((to, String::new())),
            ("references", [to, options]) => {
                let mut actions = String::new();
                for (name, word) in [("onDelete", "delete"), ("onUpdate", "update")] {
                    if let Some(action) = option(Some(options), name) {
                        actions.extend([" on ", word, " ", &literal(action).ok_or(NOT_WRITTEN)?]);
                    }
                }
                out.references = Some((to, actions));
            }
            _ => return Err(TYPE),
        }
        Ok(())
    }

    /// A default in SQL: a literal or a template `sql` without values.
    fn default(&self, file: usize, value: &Expr, dialect: Dialect, kind: &Kind) -> Option<String> {
        match peeled(value) {
            Expr::Lit(Lit::Bool(own)) if dialect == Dialect::Sqlite && *kind == Kind::Boolean => {
                Some(i32::from(own.value).to_string())
            }
            Expr::Lit(Lit::Bool(own)) => Some(own.value.to_string()),
            Expr::Lit(Lit::Num(own)) => Some(own.value.to_string()),
            Expr::TaggedTpl(own) if own.tpl.exprs.is_empty() => {
                let Expr::Ident(name) = own.tag.as_ref() else { return None };
                let own_tag = origin(self.facts, file, &name.sym);
                let is_sql = own_tag == Some(Origin::Package("drizzle-orm".to_owned(), "sql".to_owned()));
                let cooked = own.tpl.quasis.first()?.cooked.as_ref()?;
                is_sql.then(|| cooked.to_string_lossy().into_owned())
            }
            own => literal(own).map(|own| text(&own)),
        }
    }

    /// The indexes and the constraints of the function after the columns, whose parameter has the columns.
    fn extra(&self, file: usize, more: &Expr, table: &mut Table) -> Result<(), Left> {
        let Expr::Arrow(own) = peeled(more) else { return Err(EXTRA) };
        let [Pat::Ident(_)] = own.params.as_slice() else { return Err(EXTRA) };
        let all: Vec<&Expr> = match given(more).ok_or(EXTRA)? {
            Expr::Array(list) => {
                list.elems.iter().map(|own| own.as_ref().map(|own| own.expr.as_ref())).collect::<Option<_>>()
            }
            Expr::Object(own) => properties(own).map(|own| own.into_iter().map(|(_, value)| value).collect()),
            _ => None,
        }
        .ok_or(EXTRA)?;
        for expr in all {
            let (first, calls) = chain(expr).ok_or(EXTRA)?;
            let Expr::Call(call) = first else { return Err(EXTRA) };
            let Callee::Expr(callee) = &call.callee else { return Err(EXTRA) };
            let (_, function) = self.function(file, callee).ok_or(EXTRA)?;
            let given = arguments(call).ok_or(EXTRA)?;
            let name = given.first().and_then(|own| literal(own));
            match (function.as_str(), calls.as_slice()) {
                ("index", [(on, columns)]) if on == "on" => {
                    let columns = places(table, columns)?;
                    let name = name.unwrap_or_else(|| joined(table, &columns, "index"));
                    table.indexes.push(Named { name, columns });
                }
                ("unique" | "uniqueIndex", [(on, columns)]) if on == "on" => {
                    let columns = places(table, columns)?;
                    let name = name.unwrap_or_else(|| joined(table, &columns, "unique"));
                    table.uniques.push(Named { name, columns });
                }
                ("primaryKey", []) => {
                    let Some(Expr::Array(list)) = option(given.first(), "columns") else { return Err(EXTRA) };
                    let columns: Option<Vec<&Expr>> =
                        list.elems.iter().map(|own| own.as_ref().map(|own| own.expr.as_ref())).collect();
                    let columns = places(table, &columns.ok_or(EXTRA)?)?;
                    let name = option(given.first(), "name").and_then(literal);
                    table.primary_name = Some(name.unwrap_or_else(|| joined(table, &columns, "pk")));
                    table.primary = columns;
                }
                _ => return Err(EXTRA),
            }
        }
        Ok(())
    }
}

/// The columns that `t.a, t.b` are.
fn places(table: &Table, columns: &[&Expr]) -> Result<Vec<usize>, Left> {
    let place = |expr: &&Expr| {
        let (_, field) = member(peeled(expr))?;
        table.columns.iter().position(|own| own.field == field)
    };
    columns.iter().map(place).collect::<Option<_>>().ok_or(EXTRA)
}

/// The name that the library gives to a constraint.
fn joined(table: &Table, columns: &[usize], end: &str) -> String {
    let names: Vec<&str> = columns.iter().map(|at| table.columns[*at].name.as_str()).collect();
    format!("{}_{}_{end}", table.name, names.join("_"))
}

/// The name of the type of the rows of a constant: `Book` of `books`.
fn model(name: &str) -> String {
    let own = name.strip_suffix("Table").filter(|own| !own.is_empty()).unwrap_or(name);
    let one = match own {
        _ if own.ends_with("ies") => format!("{}y", &own[..own.len() - 3]),
        _ if own.ends_with("ss") || own.ends_with("us") => own.to_owned(),
        _ => own.strip_suffix('s').unwrap_or(own).to_owned(),
    };
    let (start, rest) = one.split_at_checked(1).unwrap_or((&one, ""));
    start.to_uppercase() + rest
}
