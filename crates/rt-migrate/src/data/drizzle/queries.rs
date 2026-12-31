//! A query of Drizzle as the template of `sql` that does the same.

use std::collections::{BTreeMap, HashSet};

use rtc_swc::ast::{Expr, Lit};

use crate::data::facts::{Key, Origin, origin};
use crate::data::reader::{Left, Reader, Steps, properties, unfolded};
use crate::data::sql::table::{Column, Dialect, Kind, Table, in_template};
use crate::data::sql::values::Scope;
use crate::edits::text_of;
use crate::react::values::{arguments, member, peeled};

const NOT_WRITTEN: Left = "a condition, a value or a column of a query is not written in it";
const NO_SQL: Left = "a part of a query has no single text in SQL that does the same";
const MISSING: Left = "a value may be `undefined`, which Drizzle leaves out of the query and SQL does not";
const ALIKE: Left = "a column of a query has a type that rt does not read as Drizzle does";
const RESULT: Left = "what the driver gives after a query without `returning` is not the same in rt";

/// The tables of a project that become SQL.
pub type Tables = BTreeMap<Key, Table>;

/// A query in SQL.
pub struct Query {
    /// The type of its rows; nothing when the program reads none.
    pub ty: Option<String>,
    pub text: String,
    /// What follows the template, such as `.maybeOne()`.
    pub end: &'static str,
}

/// What converts the queries of a statement.
pub struct Writer<'r, 'm> {
    pub reader: Reader<'r, 'm>,
    pub scope: Scope<'r, 'm>,
    pub tables: &'r Tables,
    pub dialect: Dialect,
    pub client: &'r Key,
    /// The names of the transactions of the statement.
    pub transactions: HashSet<String>,
}

/// The operator of SQL that a function of Drizzle is.
fn sign(dialect: Dialect, name: &str) -> Option<&'static str> {
    Some(match name {
        "eq" => "=",
        "ne" => "<>",
        "gt" => ">",
        "gte" => ">=",
        "lt" => "<",
        "lte" => "<=",
        "like" => "like",
        "notLike" => "not like",
        "ilike" if dialect == Dialect::Postgres => "ilike",
        "notIlike" if dialect == Dialect::Postgres => "not ilike",
        _ => return None,
    })
}

/// The parts of a `select`.
#[derive(Default)]
struct Selected<'e> {
    from: Option<Key>,
    columns: Option<&'e Expr>,
    joins: String,
    /// The conditions, the order and the limits, in the order of SQL.
    rest: [String; 4],
}

impl<'r> Writer<'r, '_> {
    fn text(&self) -> &'r str {
        self.reader.modules[self.scope.file].text
    }

    fn table(&self, expr: &Expr) -> Result<(Key, &'r Table), Left> {
        let key = self.reader.constant(self.scope.file, expr).ok_or(NOT_WRITTEN)?;
        let table = self.tables.get(&key).ok_or(NOT_WRITTEN)?;
        Ok((key, table))
    }

    fn quoted(&self, name: &str) -> String {
        in_template(&self.dialect.quoted(name))
    }

    /// The column that `books.title` is, with its table.
    fn column(&self, expr: &Expr) -> Option<(&'r Table, &'r Column)> {
        let (table, field) = member(peeled(expr))?;
        let (_, table) = self.table(table).ok()?;
        Some((table, table.column(&field)?))
    }

    /// A column that a query reads.
    fn read(&self, own: &Column, table: Option<&str>) -> Result<String, Left> {
        if own.is_alike(self.dialect) { Ok(in_template(&own.read(self.dialect, table))) } else { Err(ALIKE) }
    }

    /// All the columns of a table.
    fn whole(&self, table: &Table) -> Result<String, Left> {
        let all: Result<Vec<_>, _> = table.columns.iter().map(|own| self.read(own, None)).collect();
        Ok(all?.join(", "))
    }

    /// The columns of `{ id: books.id }` and the type of their rows.
    fn chosen(&self, own: &Expr, has_joins: bool) -> Result<(String, String), Left> {
        let Expr::Object(own) = peeled(own) else { return Err(NOT_WRITTEN) };
        let (mut names, mut types) = (Vec::new(), Vec::new());
        for (field, value) in properties(own).ok_or(NOT_WRITTEN)? {
            let (table, column) = self.column(value).ok_or(NO_SQL)?;
            let column = Column { field: field.clone(), ..column.clone() };
            names.push(self.read(&column, has_joins.then_some(table.name.as_str()))?);
            types.push(format!("{field}: {}", column.ty()));
        }
        Ok((names.join(", "), format!("{{ {} }}", types.join("; "))))
    }

    /// A value of the program for a column, as a parameter.
    fn value(&self, column: &Column, expr: &Expr) -> Result<String, Left> {
        if !column.is_alike(self.dialect) {
            return Err(ALIKE);
        }
        if self.has_sql(expr) {
            return Err(NO_SQL);
        }
        Ok(column.written(self.dialect, text_of(self.text(), expr)))
    }

    /// Whether an expression has something of Drizzle or another query, which is no value.
    fn has_sql(&self, expr: &Expr) -> bool {
        let is_it = |name: &str| match origin(self.reader.facts, self.scope.file, name) {
            Some(Origin::Package(package, _)) => package.starts_with("drizzle-orm"),
            Some(Origin::Own(key)) => key == *self.client || self.tables.contains_key(&key),
            None => self.transactions.contains(name),
        };
        crate::source::names(text_of(self.text(), expr)).any(is_it)
    }

    /// The function of Drizzle that an expression calls.
    fn operator<'e>(&self, expr: &'e Expr) -> Option<(String, Vec<&'e Expr>)> {
        let Expr::Call(call) = peeled(expr) else { return None };
        let rtc_swc::ast::Callee::Expr(callee) = &call.callee else { return None };
        let Expr::Ident(name) = peeled(callee) else { return None };
        match origin(self.reader.facts, self.scope.file, &name.sym) {
            Some(Origin::Package(package, name)) if package == "drizzle-orm" => Some((name, arguments(call)?)),
            _ => None,
        }
    }

    /// A condition. `has_joins` says whether the columns need the name of their table.
    fn condition(&self, expr: &Expr, has_joins: bool) -> Result<String, Left> {
        let (name, given) = self.operator(expr).ok_or(NOT_WRITTEN)?;
        if let ("and" | "or", [_, ..]) = (name.as_str(), given.as_slice()) {
            let all: Result<Vec<_>, _> = given.iter().map(|own| self.condition(own, has_joins)).collect();
            let all = all?;
            let one = all.join(&format!(" {name} "));
            return Ok(if all.len() > 1 { format!("({one})") } else { one });
        }
        if let ("not", [own]) = (name.as_str(), given.as_slice()) {
            return Ok(format!("not ({})", self.condition(own, has_joins)?));
        }
        let (table, column) = given.first().and_then(|own| self.column(own)).ok_or(NOT_WRITTEN)?;
        let of = |table: &Table, column: &Column| {
            let name = self.quoted(&column.name);
            if has_joins { format!("{}.{name}", self.quoted(&table.name)) } else { name }
        };
        let own = of(table, column);
        match (name.as_str(), &given[1..]) {
            ("isNull", []) => Ok(format!("{own} is null")),
            ("isNotNull", []) => Ok(format!("{own} is not null")),
            ("between", [low, high]) => {
                Ok(format!("{own} between {} and {}", self.value(column, low)?, self.value(column, high)?))
            }
            // The list of a column whose values need another text in SQL has no parameter for all of them.
            ("inArray", [list]) if matches!(column.kind, Kind::Text | Kind::Integer | Kind::Float) => {
                if self.has_sql(list) || self.reader.facts[self.scope.file].has("sql") {
                    return Err(NO_SQL);
                }
                Ok(format!("{own} in ${{sql.in({})}}", text_of(self.text(), *list)))
            }
            (name, [value]) => {
                let sign = sign(self.dialect, name).ok_or(NO_SQL)?;
                let value = match self.column(value) {
                    Some((table, column)) => of(table, column),
                    None => self.value(column, value)?,
                };
                Ok(format!("{own} {sign} {value}"))
            }
            _ => Err(NO_SQL),
        }
    }

    fn order(&self, given: &[&Expr], has_joins: bool) -> Result<String, Left> {
        let one = |own: &&Expr| {
            let (word, column) = match self.operator(own) {
                Some((name, given)) if name == "desc" => (" desc", given.first().copied()),
                Some((name, given)) if name == "asc" => ("", given.first().copied()),
                Some(_) => return Err(NO_SQL),
                None => ("", Some(*own)),
            };
            let (table, column) = column.and_then(|own| self.column(own)).ok_or(NOT_WRITTEN)?;
            let name = self.quoted(&column.name);
            let name = if has_joins { format!("{}.{name}", self.quoted(&table.name)) } else { name };
            Ok(format!("{name}{word}"))
        };
        Ok(given.iter().map(one).collect::<Result<Vec<_>, _>>()?.join(", "))
    }

    /// A number of rows.
    fn count(&self, expr: &Expr) -> Result<String, Left> {
        if let Expr::Lit(Lit::Num(own)) = peeled(expr) {
            return Ok(own.value.to_string());
        }
        if self.scope.is_there(expr) { Ok(format!("${{{}}}", text_of(self.text(), expr))) } else { Err(MISSING) }
    }

    /// The query of the steps after the database. `is_read` says whether the program reads what it gives.
    pub fn query(&self, steps: &Steps<'_>, is_read: bool) -> Result<Query, Left> {
        let [(first, given), rest @ ..] = steps.as_slice() else { return Err(NO_SQL) };
        match (first.as_str(), given.as_deref()) {
            ("select", Some(columns)) if columns.len() < 2 => self.select(columns.first().copied(), rest),
            ("insert", Some([table])) => self.insert(table, rest, is_read),
            ("update", Some([table])) => self.update(table, rest, is_read),
            ("delete", Some([table])) => self.delete(table, rest, is_read),
            ("query", None) => self.relational(rest),
            _ => Err(NO_SQL),
        }
    }

    fn select<'e>(&self, columns: Option<&'e Expr>, rest: &Steps2<'e>) -> Result<Query, Left> {
        let has_joins = rest.iter().any(|(name, _)| name == "innerJoin");
        let mut own = Selected { columns, ..Selected::default() };
        for (name, given) in rest {
            match (name.as_str(), given.as_deref()) {
                ("from", Some([table])) => own.from = Some(self.table(table)?.0),
                ("innerJoin", Some([table, on])) => {
                    let (_, table) = self.table(table)?;
                    let on = self.condition(on, true)?;
                    own.joins.extend([" join ", &self.quoted(&table.name), " on ", &on]);
                }
                ("where", Some([on])) => own.rest[0] = format!(" where {}", self.condition(on, has_joins)?),
                ("orderBy", Some(given)) => own.rest[1] = format!(" order by {}", self.order(given, has_joins)?),
                ("limit", Some([n])) => own.rest[2] = format!(" limit {}", self.count(n)?),
                ("offset", Some([n])) => own.rest[3] = format!(" offset {}", self.count(n)?),
                _ => return Err(NO_SQL),
            }
        }
        let table = &self.tables[&own.from.clone().ok_or(NOT_WRITTEN)?];
        // Without a limit only PostgreSQL has an offset.
        if self.dialect != Dialect::Postgres && own.rest[2].is_empty() && !own.rest[3].is_empty() {
            return Err(NO_SQL);
        }
        let (names, ty) = match own.columns {
            Some(columns) => self.chosen(columns, has_joins)?,
            // The rows of a join have an object for each table.
            None if has_joins => return Err(NO_SQL),
            None => (self.whole(table)?, table.model.clone()),
        };
        let text = format!("select {names} from {}{}{}", self.quoted(&table.name), own.joins, own.rest.concat());
        Ok(Query { ty: Some(ty), text, end: "" })
    }

    /// `returning`, when the query has it.
    fn returned(
        &self,
        table: &Table,
        last: Option<&Step<'_>>,
        is_read: bool,
    ) -> Result<(Option<String>, String), Left> {
        match last.map(|(name, given)| (name.as_str(), given.as_deref())) {
            None if is_read => Err(RESULT),
            None => Ok((None, String::new())),
            Some(("returning", _)) if self.dialect == Dialect::Mysql => Err(NO_SQL),
            Some(("returning", Some([]))) => {
                Ok((Some(table.model.clone()), format!(" returning {}", self.whole(table)?)))
            }
            Some(("returning", Some([columns]))) => {
                let (names, ty) = self.chosen(columns, false)?;
                Ok((Some(ty), format!(" returning {names}")))
            }
            _ => Err(NO_SQL),
        }
    }

    /// The values of an object by its columns, from its fields or from those of its type.
    fn fields(&self, table: &'r Table, expr: &Expr) -> Result<Vec<(&'r Column, String, bool)>, Left> {
        let column = |name: &str| table.column(name).ok_or(NOT_WRITTEN);
        if let Expr::Object(own) = peeled(expr) {
            let own = unfolded(own);
            let all = properties(&own).ok_or(NOT_WRITTEN)?;
            let one = |(name, value): (String, &Expr)| {
                let column = column(&name)?;
                Ok((column, self.value(column, value)?, self.scope.is_there(value)))
            };
            return all.into_iter().map(one).collect();
        }
        let Expr::Ident(name) = peeled(expr) else { return Err(NOT_WRITTEN) };
        let ty = self.scope.type_of(expr).ok_or(NOT_WRITTEN)?;
        let one = |own: crate::data::sql::values::Property<'_>| {
            let column = column(&own.name)?;
            if !column.is_alike(self.dialect) {
                return Err(ALIKE);
            }
            Ok((column, column.written(self.dialect, &format!("{}.{}", name.sym, own.name)), !own.is_optional))
        };
        self.scope.fields(ty).ok_or(NOT_WRITTEN)?.into_iter().map(one).collect()
    }

    fn insert(&self, table: &Expr, rest: &Steps2<'_>, is_read: bool) -> Result<Query, Left> {
        let (_, table) = self.table(table)?;
        let [(name, Some(values)), rest @ ..] = rest else { return Err(NO_SQL) };
        let ([value], "values", true) = (values.as_slice(), name.as_str(), rest.len() < 2) else {
            return Err(NO_SQL);
        };
        let fields = self.fields(table, value)?;
        // One that is not there is `null` for a column without a default, as in Drizzle.
        if fields.is_empty() || fields.iter().any(|(column, _, is_there)| column.default.is_some() && !is_there) {
            return Err(MISSING);
        }
        let names: Vec<String> = fields.iter().map(|(column, ..)| self.quoted(&column.name)).collect();
        let values: Vec<&str> = fields.iter().map(|(_, value, _)| value.as_str()).collect();
        let (ty, returning) = self.returned(table, rest.first(), is_read)?;
        let (table, names, values) = (self.quoted(&table.name), names.join(", "), values.join(", "));
        Ok(Query { ty, text: format!("insert into {table} ({names}) values ({values}){returning}"), end: "" })
    }

    /// `where` and `returning` after a change.
    fn changed(
        &self,
        table: &Table,
        rest: &Steps2<'_>,
        is_read: bool,
    ) -> Result<(String, Option<String>, String), Left> {
        let (on, rest) = match rest {
            [(name, Some(given)), rest @ ..] if name == "where" => {
                let [on] = given.as_slice() else { return Err(NO_SQL) };
                (format!(" where {}", self.condition(on, false)?), rest)
            }
            rest => (String::new(), rest),
        };
        if rest.len() > 1 {
            return Err(NO_SQL);
        }
        let (ty, returning) = self.returned(table, rest.first(), is_read)?;
        Ok((on, ty, returning))
    }

    fn update(&self, table: &Expr, rest: &Steps2<'_>, is_read: bool) -> Result<Query, Left> {
        let (_, table) = self.table(table)?;
        let [(name, Some(values)), rest @ ..] = rest else { return Err(NO_SQL) };
        let ([value], "set") = (values.as_slice(), name.as_str()) else { return Err(NO_SQL) };
        let fields = self.fields(table, value)?;
        if fields.is_empty() || fields.iter().any(|(.., is_there)| !is_there) {
            return Err(MISSING);
        }
        let set = fields.iter().map(|(column, value, _)| format!("{} = {value}", self.quoted(&column.name)));
        let set = set.collect::<Vec<_>>().join(", ");
        let (on, ty, returning) = self.changed(table, rest, is_read)?;
        Ok(Query { ty, text: format!("update {} set {set}{on}{returning}", self.quoted(&table.name)), end: "" })
    }

    fn delete(&self, table: &Expr, rest: &Steps2<'_>, is_read: bool) -> Result<Query, Left> {
        let (_, table) = self.table(table)?;
        let (on, ty, returning) = self.changed(table, rest, is_read)?;
        Ok(Query { ty, text: format!("delete from {}{on}{returning}", self.quoted(&table.name)), end: "" })
    }

    /// `query.books.findMany({ where, orderBy, limit, offset })`, whose table has the name of its constant.
    fn relational(&self, rest: &Steps2<'_>) -> Result<Query, Left> {
        let [(table, None), (name, Some(given))] = rest else { return Err(NO_SQL) };
        let table = self.tables.iter().find(|(key, _)| key.name == *table).ok_or(NOT_WRITTEN)?.1;
        let is_first = name == "findFirst";
        if !is_first && name != "findMany" || given.len() > 1 {
            return Err(NO_SQL);
        }
        let options = match given.first().map(|own| peeled(own)) {
            None => Vec::new(),
            Some(Expr::Object(own)) => properties(own).ok_or(NOT_WRITTEN)?,
            Some(_) => return Err(NOT_WRITTEN),
        };
        let mut parts: [String; 4] = Default::default();
        for (name, value) in options {
            match name.as_str() {
                "where" => parts[0] = format!(" where {}", self.condition(value, false)?),
                "orderBy" => {
                    let all: Vec<&Expr> = match peeled(value) {
                        Expr::Array(list) => list.elems.iter().flatten().map(|own| own.expr.as_ref()).collect(),
                        own => vec![own],
                    };
                    parts[1] = format!(" order by {}", self.order(&all, false)?);
                }
                "limit" if !is_first => parts[2] = format!(" limit {}", self.count(value)?),
                "offset" => parts[3] = format!(" offset {}", self.count(value)?),
                _ => return Err(NO_SQL),
            }
        }
        if is_first {
            " limit 1".clone_into(&mut parts[2]);
        }
        if self.dialect != Dialect::Postgres && parts[2].is_empty() && !parts[3].is_empty() {
            return Err(NO_SQL);
        }
        let text = format!("select {} from {}{}", self.whole(table)?, self.quoted(&table.name), parts.concat());
        Ok(Query { ty: Some(table.model.clone()), text, end: if is_first { ".maybeOne()" } else { "" } })
    }
}

type Step<'e> = (String, Option<Vec<&'e Expr>>);
type Steps2<'e> = [Step<'e>];
