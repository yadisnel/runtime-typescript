//! A query of the client of Prisma as the template of `sql` that does the same.

use rtc_swc::ast::{Expr, Lit, ObjectLit, UnaryOp};
use rtc_syntax::walk::{Visit, walk_expr};

use super::schema::{Given, Model, Schema};
use super::{Named, Names};
use crate::data::reader::{Left, Reader, properties, unfolded};
use crate::data::sql::table::{Column, Dialect, Kind, Table, in_template};
use crate::data::sql::values::Scope;
use crate::edits::{Edits, range, text_of};
use crate::react::values::{member, peeled};

const NOT_WRITTEN: Left = "a condition, a value or a column of a query is not written in it";
const NO_SQL: Left = "a part of a query has no single text in SQL that does the same";
const MISSING: Left = "a value may be `undefined`, which Prisma leaves out of the query and SQL does not";
const NOTHING: Left = "a value of a condition may be `null` or `undefined`, and then Prisma asks something else";
const ALIKE: Left = "a column of a query has a type that rt does not read as Prisma does";
const RELATION: Left = "a query reads or writes the rows of a relation";
const GIVEN: Left = "Prisma gives a value to a field that rt does not make";
const RETURNING: Left = "MySQL does not give the row that a query changes";
const VALUE: Left = "a value of a query needs the client of Prisma";

/// What the program gets from a query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// The list of its rows, or nothing that the program reads.
    Rows,
    /// Its only row.
    One,
    /// A row or `null`.
    Maybe,
    /// The number of a row.
    Count,
    /// How many rows it changed.
    Changed,
}

/// A query in SQL.
pub struct Query {
    pub ty: Option<String>,
    pub text: String,
    pub shape: Shape,
}

/// The options of a query, or the fields of an object of it.
type Fields<'e> = Vec<(String, &'e Expr)>;

/// The value of a column in SQL, and whether the program always has one.
struct Set<'r> {
    column: &'r Column,
    value: String,
    is_there: bool,
}

/// What converts the queries of a statement.
pub struct Writer<'r, 'm> {
    pub reader: Reader<'r, 'm>,
    /// Where `null` is a value, and where it is not.
    pub scope: Scope<'r, 'm>,
    pub strict: Scope<'r, 'm>,
    pub schema: &'r Schema,
    pub names: Names<'r, 'm>,
}

/// The objects of a list, or the only one.
fn objects(expr: &Expr) -> Result<Vec<&ObjectLit>, Left> {
    let one = |own: &'_ Expr| matches!(peeled(own), Expr::Object(_));
    match peeled(expr) {
        Expr::Object(own) => Ok(vec![own]),
        Expr::Array(list) => {
            let all = list.elems.iter().map(|own| match own {
                Some(own) if own.spread.is_none() && one(&own.expr) => match peeled(&own.expr) {
                    Expr::Object(own) => Ok(own),
                    _ => Err(NOT_WRITTEN),
                },
                _ => Err(NOT_WRITTEN),
            });
            all.collect()
        }
        _ => Err(NOT_WRITTEN),
    }
}

fn is_null(expr: &Expr) -> bool {
    matches!(peeled(expr), Expr::Lit(Lit::Null(_)))
}

fn all_of(conditions: &[String]) -> String {
    conditions.join(" and ")
}

/// The operator of SQL that a filter is.
fn sign(name: &str) -> Option<&'static str> {
    Some(match name {
        "equals" => "=",
        "not" => "<>",
        "gt" => ">",
        "gte" => ">=",
        "lt" => "<",
        "lte" => "<=",
        _ => return None,
    })
}

impl<'r> Writer<'r, '_> {
    fn dialect(&self) -> Dialect {
        self.schema.dialect
    }

    fn quoted(&self, name: &str) -> String {
        in_template(&self.dialect().quoted(name))
    }

    /// The text of a value, with the texts of the enums that it names.
    fn text(&self, expr: &Expr) -> Result<String, Left> {
        let mut found = Values { names: &self.names, edits: Edits::default(), is_left: false };
        found.expr(expr);
        if found.is_left {
            return Err(VALUE);
        }
        let whole = self.reader.modules[self.scope.file].text;
        if found.edits.is_empty() {
            return Ok(text_of(whole, expr).to_owned());
        }
        found.edits.made(whole, range(expr)).ok_or(VALUE)
    }

    fn value(&self, column: &Column, expr: &Expr) -> Result<String, Left> {
        if !column.is_alike(self.dialect()) {
            return Err(ALIKE);
        }
        Ok(column.written(self.dialect(), &self.text(expr)?))
    }

    fn read(&self, own: &Column) -> Result<String, Left> {
        if own.is_alike(self.dialect()) { Ok(in_template(&own.read(self.dialect(), None))) } else { Err(ALIKE) }
    }

    fn whole(&self, table: &Table) -> Result<String, Left> {
        Ok(table.columns.iter().map(|own| self.read(own)).collect::<Result<Vec<_>, _>>()?.join(", "))
    }

    /// The columns that `select` names and the type of their rows, or all of them.
    fn chosen(&self, model: &Model, select: Option<&Expr>) -> Result<(String, String), Left> {
        let table = &model.table;
        let Some(select) = select else { return Ok((self.whole(table)?, table.model.clone())) };
        let Expr::Object(own) = peeled(select) else { return Err(NOT_WRITTEN) };
        let (mut names, mut types) = (Vec::new(), Vec::new());
        for (field, value) in properties(own).ok_or(NOT_WRITTEN)? {
            let Expr::Lit(Lit::Bool(is_read)) = peeled(value) else { return Err(NO_SQL) };
            if !is_read.value {
                continue;
            }
            let column = column(model, &field)?;
            names.push(self.read(column)?);
            types.push(format!("{field}: {}", column.ty()));
        }
        if names.is_empty() { Err(NO_SQL) } else { Ok((names.join(", "), format!("{{ {} }}", types.join("; ")))) }
    }

    /// Whether the code says that a value is there. That of an enum is always.
    fn is_there(&self, scope: &Scope<'_, '_>, value: &Expr) -> bool {
        member(peeled(value)).is_some_and(|(own, name)| self.names.choice(own, &name).is_some())
            || scope.is_there(value)
    }

    /// The conditions of an object of `where`, all of which are true.
    fn conditions(&self, model: &'r Model, own: &ObjectLit) -> Result<Vec<String>, Left> {
        let own = unfolded(own);
        let mut out = Vec::new();
        for (name, value) in properties(&own).ok_or(NOT_WRITTEN)? {
            match name.as_str() {
                "AND" => {
                    for own in objects(value)? {
                        out.extend(self.conditions(model, own)?);
                    }
                }
                "OR" => {
                    let groups = objects(value)?.into_iter().map(|own| self.group(model, own));
                    let groups = groups.collect::<Result<Vec<_>, _>>()?;
                    if groups.is_empty() {
                        return Err(NO_SQL);
                    }
                    out.push(format!("({})", groups.join(" or ")));
                }
                "NOT" => {
                    for own in objects(value)? {
                        out.push(format!("not ({})", self.group(model, own)?));
                    }
                }
                name => match together(&model.table, name) {
                    Some(columns) => out.extend(self.key(&columns, value)?),
                    None => out.extend(self.compared(column(model, name)?, value)?),
                },
            }
        }
        Ok(out)
    }

    /// The conditions of an object as only one, which goes between others with `or`.
    fn group(&self, model: &'r Model, own: &ObjectLit) -> Result<String, Left> {
        let all = self.conditions(model, own)?;
        if all.is_empty() { Err(NO_SQL) } else { Ok(all_of(&all)) }
    }

    /// The condition of `{ a_b: { a, b } }`, the name of a key of several columns.
    fn key(&self, columns: &[&'r Column], value: &Expr) -> Result<Vec<String>, Left> {
        let Expr::Object(own) = peeled(value) else { return Err(NOT_WRITTEN) };
        let own = unfolded(own);
        let fields = properties(&own).ok_or(NOT_WRITTEN)?;
        let one = |column: &&'r Column| {
            let (_, value) = fields.iter().find(|(name, _)| *name == column.field).ok_or(NOT_WRITTEN)?;
            self.simple(column, "=", value)
        };
        columns.iter().map(one).collect()
    }

    /// `column sign value`.
    fn simple(&self, column: &Column, sign: &str, value: &Expr) -> Result<String, Left> {
        if !self.is_there(&self.strict, value) {
            return Err(NOTHING);
        }
        Ok(format!("{} {sign} {}", self.quoted(&column.name), self.value(column, value)?))
    }

    fn compared(&self, column: &Column, value: &Expr) -> Result<Vec<String>, Left> {
        let name = self.quoted(&column.name);
        if is_null(value) {
            return Ok(vec![format!("{name} is null")]);
        }
        let Expr::Object(own) = peeled(value) else { return Ok(vec![self.simple(column, "=", value)?]) };
        let own = unfolded(own);
        let mut out = Vec::new();
        for (operator, value) in properties(&own).ok_or(NOT_WRITTEN)? {
            out.push(match (operator.as_str(), sign(&operator)) {
                ("equals", _) if is_null(value) => format!("{name} is null"),
                ("not", _) if is_null(value) => format!("{name} is not null"),
                (_, Some(_)) if matches!(peeled(value), Expr::Object(_)) => return Err(NO_SQL),
                (_, Some(sign)) => self.simple(column, sign, value)?,
                ("in", _) => self.within(column, value)?,
                ("contains", _) => self.like(column, ("%", "%"), value)?,
                ("startsWith", _) => self.like(column, ("", "%"), value)?,
                ("endsWith", _) => self.like(column, ("%", ""), value)?,
                _ => return Err(NO_SQL),
            });
        }
        if out.is_empty() { Err(NO_SQL) } else { Ok(out) }
    }

    fn within(&self, column: &Column, list: &Expr) -> Result<String, Left> {
        // The list of a column whose values need another text in SQL has no parameter for all of them.
        if !matches!(column.kind, Kind::Text | Kind::Integer | Kind::Float)
            || self.reader.facts[self.scope.file].has("sql")
        {
            return Err(NO_SQL);
        }
        if !self.is_there(&self.strict, list) {
            return Err(NOTHING);
        }
        Ok(format!("{} in ${{sql.in({})}}", self.quoted(&column.name), self.text(list)?))
    }

    /// A text inside another one, whose `%` and `_` are any text for Prisma too.
    fn like(&self, column: &Column, (before, after): (&str, &str), value: &Expr) -> Result<String, Left> {
        if column.kind != Kind::Text || column.sql == "uuid" {
            return Err(NO_SQL);
        }
        if !self.is_there(&self.strict, value) {
            return Err(NOTHING);
        }
        Ok(format!("{} like ${{`{before}${{{}}}{after}`}}", self.quoted(&column.name), self.text(value)?))
    }

    /// ` where …`, or no text without conditions.
    fn chosen_rows(&self, model: &'r Model, options: &Fields<'_>) -> Result<String, Left> {
        let Some(own) = option(options, "where") else { return Ok(String::new()) };
        let Expr::Object(own) = peeled(own) else { return Err(NOT_WRITTEN) };
        let all = self.conditions(model, own)?;
        Ok(if all.is_empty() { String::new() } else { format!(" where {}", all_of(&all)) })
    }

    fn order(&self, model: &'r Model, own: &Expr) -> Result<String, Left> {
        let mut out = Vec::new();
        for own in objects(own)? {
            for (field, value) in properties(own).ok_or(NOT_WRITTEN)? {
                let name = self.quoted(&column(model, &field)?.name);
                out.push(match peeled(value) {
                    Expr::Lit(Lit::Str(own)) if own.value.to_string_lossy() == "asc" => name,
                    Expr::Lit(Lit::Str(own)) if own.value.to_string_lossy() == "desc" => format!("{name} desc"),
                    Expr::Object(_) => return Err(NO_SQL),
                    _ => return Err(NOT_WRITTEN),
                });
            }
        }
        Ok(if out.is_empty() { String::new() } else { format!(" order by {}", out.join(", ")) })
    }

    /// A number of rows. A negative one counts from the end, which SQL does not.
    fn count(&self, expr: &Expr) -> Result<String, Left> {
        match peeled(expr) {
            Expr::Lit(Lit::Num(own)) => Ok(own.value.to_string()),
            Expr::Unary(own) if own.op == UnaryOp::Minus => Err(NO_SQL),
            own if self.is_there(&self.strict, own) => Ok(format!("${{{}}}", self.text(own)?)),
            _ => Err(NOTHING),
        }
    }

    /// `client.book.findMany({ … })`. `is_read` says whether the program reads what it gives.
    pub fn query(&self, name: &str, method: &str, given: &[&Expr], is_read: bool) -> Result<Query, Left> {
        let model = self.schema.model(name).ok_or(NOT_WRITTEN)?;
        let empty = ObjectLit { span: rtc_swc::common::DUMMY_SP, props: Vec::new() };
        let own = match given {
            [] => empty,
            [own] if let Expr::Object(own) = peeled(own) => unfolded(own),
            _ => return Err(NOT_WRITTEN),
        };
        let options = properties(&own).ok_or(NOT_WRITTEN)?;
        let takes: &[&str] = match method {
            "findMany" => &["where", "orderBy", "take", "skip", "select"],
            "findFirst" => &["where", "orderBy", "skip", "select"],
            "findUnique" | "delete" => &["where", "select"],
            "count" | "deleteMany" => &["where"],
            "create" => &["data", "select"],
            "createMany" => &["data"],
            "update" => &["where", "data", "select"],
            "updateMany" => &["where", "data"],
            _ => return Err(NO_SQL),
        };
        if let Some((name, _)) = options.iter().find(|(name, _)| !takes.contains(&name.as_str())) {
            return Err(if name == "include" { RELATION } else { NO_SQL });
        }
        match method {
            "findMany" | "findFirst" | "findUnique" => self.select(model, method, &options),
            "count" => {
                let on = self.chosen_rows(model, &options)?;
                let text = format!("select count(*) as {} from {}{on}", self.quoted("count"), self.table(model));
                Ok(Query { ty: Some("{ count: number }".to_owned()), text, shape: Shape::Count })
            }
            "create" | "createMany" => self.insert(model, method == "createMany", &options, is_read),
            _ => self.change(model, method, &options, is_read),
        }
    }

    fn table(&self, model: &Model) -> String {
        self.quoted(&model.table.name)
    }

    fn select(&self, model: &'r Model, method: &str, options: &Fields<'_>) -> Result<Query, Left> {
        let (names, ty) = self.chosen(model, option(options, "select"))?;
        let on = self.chosen_rows(model, options)?;
        let order = option(options, "orderBy").map(|own| self.order(model, own)).transpose()?.unwrap_or_default();
        let limit = match option(options, "take") {
            Some(own) => format!(" limit {}", self.count(own)?),
            None if method == "findFirst" => " limit 1".to_owned(),
            None => String::new(),
        };
        let offset = match option(options, "skip") {
            // Only PostgreSQL has it without a limit.
            Some(_) if limit.is_empty() && self.dialect() != Dialect::Postgres => return Err(NO_SQL),
            Some(own) => format!(" offset {}", self.count(own)?),
            None => String::new(),
        };
        let shape = if method == "findMany" { Shape::Rows } else { Shape::Maybe };
        let text = format!("select {names} from {}{on}{order}{limit}{offset}", self.table(model));
        Ok(Query { ty: Some(ty), text, shape })
    }

    /// The columns that an object of `data` gives, from its fields or from those of its type.
    fn data(&self, model: &'r Model, expr: &Expr) -> Result<Vec<Set<'r>>, Left> {
        if let Expr::Object(own) = peeled(expr) {
            let own = unfolded(own);
            let one = |(name, value): (String, &Expr)| {
                let column = column(model, &name)?;
                let is_there = self.is_there(&self.scope, value);
                Ok(Set { column, value: self.set(column, value)?, is_there })
            };
            return properties(&own).ok_or(NOT_WRITTEN)?.into_iter().map(one).collect();
        }
        let Expr::Ident(name) = peeled(expr) else { return Err(NOT_WRITTEN) };
        let ty = self.scope.type_of(expr).ok_or(NOT_WRITTEN)?;
        let fields = self.scope.fields(ty).ok_or(NOT_WRITTEN)?;
        let one = |own: crate::data::sql::values::Property<'_>| {
            let column = column(model, &own.name)?;
            if !column.is_alike(self.dialect()) {
                return Err(ALIKE);
            }
            let value = column.written(self.dialect(), &format!("{}.{}", name.sym, own.name));
            Ok(Set { column, value, is_there: !own.is_optional })
        };
        fields.into_iter().map(one).collect()
    }

    /// A value of `data`, which may be a sum with the one of the row.
    fn set(&self, column: &Column, value: &Expr) -> Result<String, Left> {
        let Expr::Object(own) = peeled(value) else { return self.value(column, value) };
        let own = unfolded(own);
        let fields = properties(&own).ok_or(NOT_WRITTEN)?;
        let [(name, value)] = fields.as_slice() else { return Err(NO_SQL) };
        let sign = match name.as_str() {
            "increment" => "+",
            "decrement" => "-",
            _ => return Err(NO_SQL),
        };
        if !matches!(column.kind, Kind::Integer | Kind::Float) || !self.is_there(&self.strict, value) {
            return Err(NO_SQL);
        }
        Ok(format!("{} {sign} {}", self.quoted(&column.name), self.value(column, value)?))
    }

    /// Adds the values that the client gives to the fields that `takes` takes and the program does not.
    fn given(&self, model: &'r Model, sets: &mut Vec<Set<'r>>, takes: impl Fn(Given) -> bool) -> Result<(), Left> {
        for (field, given) in model.given.iter().filter(|(_, own)| takes(**own)) {
            let column = column(model, field)?;
            if sets.iter().any(|own| own.column.field == *field) {
                continue;
            }
            let value = match given {
                Given::Updated | Given::Now => "new Date()",
                Given::Uuid => "crypto.randomUUID()",
                Given::Unknown => return Err(GIVEN),
            };
            if !column.is_alike(self.dialect()) {
                return Err(ALIKE);
            }
            sets.push(Set { column, value: column.written(self.dialect(), value), is_there: true });
        }
        Ok(())
    }

    fn insert(&self, model: &'r Model, is_many: bool, options: &Fields<'_>, is_read: bool) -> Result<Query, Left> {
        let data = option(options, "data").ok_or(NOT_WRITTEN)?;
        let rows: Vec<&Expr> = match peeled(data) {
            Expr::Array(list) if is_many => {
                let one =
                    |own: &'_ Option<rtc_swc::ast::ExprOrSpread>| own.as_ref().is_some_and(|own| own.spread.is_none());
                if !list.elems.iter().all(one) {
                    return Err(NOT_WRITTEN);
                }
                list.elems.iter().flatten().map(|own| own.expr.as_ref()).collect()
            }
            _ => vec![data],
        };
        let mut names: Option<Vec<&str>> = None;
        let mut values = Vec::new();
        for row in rows {
            let is_sum = matches!(peeled(row), Expr::Object(own) if has_object(own));
            let mut sets = self.data(model, row)?;
            // One that is not there is `null` for a column without a default.
            let has_other = |own: &Set<'_>| own.column.default.is_some() || model.given.contains_key(&own.column.field);
            if is_sum || sets.iter().any(|own| !own.is_there && has_other(own)) {
                return Err(if is_sum { NO_SQL } else { MISSING });
            }
            self.given(model, &mut sets, |_| true)?;
            sets.sort_by_key(|own| model.table.columns.iter().position(|other| other.field == own.column.field));
            let own: Vec<&str> = sets.iter().map(|own| own.column.name.as_str()).collect();
            if own.is_empty() || names.as_ref().is_some_and(|names| *names != own) {
                return Err(NO_SQL);
            }
            names = Some(own);
            let row: Vec<&str> = sets.iter().map(|own| own.value.as_str()).collect();
            values.push(format!("({})", row.join(", ")));
        }
        let names = names.ok_or(NO_SQL)?;
        let names = names.iter().map(|name| self.quoted(name)).collect::<Vec<_>>().join(", ");
        let text = format!("insert into {} ({names}) values {}", self.table(model), values.join(", "));
        match (is_many, is_read) {
            (true, true) => Ok(Query { ty: None, text, shape: Shape::Changed }),
            (_, false) => Ok(Query { ty: None, text, shape: Shape::Rows }),
            (false, true) => self.returned(model, options, true, &text),
        }
    }

    /// A change of one row, which fails when it is not there, with what the program reads of it.
    fn returned(&self, model: &Model, options: &Fields<'_>, is_read: bool, text: &str) -> Result<Query, Left> {
        if self.dialect() == Dialect::Mysql {
            return Err(RETURNING);
        }
        let first = model.table.primary.first().map(|at| &model.table.columns[*at]);
        let (names, ty) = match first {
            Some(own) if !is_read => (self.read(own)?, format!("{{ {}: {} }}", own.field, own.ty())),
            _ => self.chosen(model, option(options, "select"))?,
        };
        Ok(Query { ty: Some(ty), text: format!("{text} returning {names}"), shape: Shape::One })
    }

    /// An `update` or a `delete`.
    fn change(&self, model: &'r Model, method: &str, options: &Fields<'_>, is_read: bool) -> Result<Query, Left> {
        let on = self.chosen_rows(model, options)?;
        let is_many = method.ends_with("Many");
        if !is_many && on.is_empty() {
            return Err(NOT_WRITTEN);
        }
        let text = if method.starts_with("delete") {
            format!("delete from {}{on}", self.table(model))
        } else {
            let mut sets = self.data(model, option(options, "data").ok_or(NOT_WRITTEN)?)?;
            if sets.is_empty() || sets.iter().any(|own| !own.is_there) {
                return Err(MISSING);
            }
            self.given(model, &mut sets, |own| own == Given::Updated)?;
            let sets = sets.iter().map(|own| format!("{} = {}", self.quoted(&own.column.name), own.value));
            format!("update {} set {}{on}", self.table(model), sets.collect::<Vec<_>>().join(", "))
        };
        match (is_many, is_read) {
            (true, true) => Ok(Query { ty: None, text, shape: Shape::Changed }),
            (true, false) => Ok(Query { ty: None, text, shape: Shape::Rows }),
            (false, _) => self.returned(model, options, is_read, &text),
        }
    }
}

fn column<'r>(model: &'r Model, field: &str) -> Result<&'r Column, Left> {
    if model.relations.iter().any(|own| own == field) {
        return Err(RELATION);
    }
    model.table.column(field).ok_or(NO_SQL)
}

fn option<'e>(options: &Fields<'e>, name: &str) -> Option<&'e Expr> {
    options.iter().find(|(own, _)| own == name).map(|(_, value)| *value)
}

/// Whether an object has another one in it, such as `{ increment: 1 }`.
fn has_object(own: &ObjectLit) -> bool {
    properties(&unfolded(own)).is_some_and(|all| all.iter().any(|(_, own)| matches!(peeled(own), Expr::Object(_))))
}

/// The columns of the key that Prisma calls `a_b`.
fn together<'t>(table: &'t Table, name: &str) -> Option<Vec<&'t Column>> {
    let keys = std::iter::once(&table.primary).chain(table.uniques.iter().map(|own| &own.columns));
    let mut keys = keys.filter(|own| own.len() > 1).map(|own| own.iter().map(|at| &table.columns[*at]).collect());
    keys.find(|own: &Vec<&Column>| own.iter().map(|own| own.field.as_str()).collect::<Vec<_>>().join("_") == name)
}

/// The visit of a value: the texts of the enums that it names, and whether it needs the client.
struct Values<'w, 'r, 'm> {
    names: &'w Names<'r, 'm>,
    edits: Edits,
    is_left: bool,
}

impl<'v> Visit<'v> for Values<'_, '_, '_> {
    fn expr(&mut self, expr: &'v Expr) {
        if let Some(text) = member(expr).and_then(|(own, name)| self.names.choice(own, &name)) {
            return self.edits.replace(range(expr), text);
        }
        if let Expr::Ident(name) = expr
            && self.names.named(&name.sym) != Named::Other
        {
            self.is_left = true;
        }
        walk_expr(self, expr);
    }
}
