//! The tables of a `schema.prisma`, with the names that `prisma migrate` gives.

use std::collections::BTreeMap;

use crate::data::sql::table::{Choices, Column, Dialect, Foreign, Kind, Named, Table, text};

/// Why the schema is left.
pub type Left = &'static str;

const SYNTAX: Left = "a line of the schema is not one that rt reads";
const PROVIDER: Left = "the schema has a database that rt does not have";
const TYPE: Left = "a field has a type or a default that rt does not have in SQL";
const RELATION: Left = "a relation of the schema needs a table that no model declares";

/// What gives a column its value when the program does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Given {
    /// `new Date()`, also in each change.
    Updated,
    /// `new Date()`.
    Now,
    /// `crypto.randomUUID()`.
    Uuid,
    /// The client gives a value that rt does not make.
    Unknown,
}

/// A model with what only the client knows.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub table: Table,
    /// By the names of the fields.
    pub given: BTreeMap<String, Given>,
    /// The fields that are other models.
    pub relations: Vec<String>,
}

#[derive(Debug)]
pub struct Schema {
    pub dialect: Dialect,
    /// The variable with the address of the database, or the address.
    pub url: Url,
    pub models: Vec<Model>,
    /// With the names that they have in the program.
    pub enums: Vec<(String, Choices)>,
}

impl Schema {
    /// The model of `client.book`.
    pub fn model(&self, name: &str) -> Option<&Model> {
        self.models.iter().find(|own| {
            let mut all = own.table.model.chars();
            let first = all.next().into_iter().flat_map(char::to_lowercase);
            first.chain(all).eq(name.chars())
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Url {
    Environment(String),
    Written(String),
}

/// `@name(arguments)` of a field, or `@@name(arguments)` of a model.
#[derive(Debug)]
struct Attribute<'t> {
    name: &'t str,
    /// The arguments, with their names when they have one.
    given: Vec<(Option<&'t str>, &'t str)>,
}

impl<'t> Attribute<'t> {
    fn argument(&self, name: &str) -> Option<&'t str> {
        self.given.iter().find(|(own, _)| *own == Some(name)).map(|(_, value)| *value)
    }

    /// The argument with that name, or the first one, which needs none.
    fn first(&self, name: &str) -> Option<&'t str> {
        self.argument(name).or_else(|| self.given.iter().find(|(own, _)| own.is_none()).map(|(_, value)| *value))
    }
}

struct Field<'t> {
    name: &'t str,
    ty: &'t str,
    is_optional: bool,
    is_list: bool,
    attributes: Vec<Attribute<'t>>,
}

struct Block<'t> {
    kind: &'t str,
    name: &'t str,
    lines: Vec<&'t str>,
}

/// `line` without its comment.
fn uncommented(line: &str) -> &str {
    let mut is_text = false;
    let mut before = ' ';
    for (at, own) in line.char_indices() {
        match own {
            '"' if before != '\\' => is_text = !is_text,
            '/' if !is_text && line[at..].starts_with("//") => return line[..at].trim(),
            _ => {}
        }
        before = own;
    }
    line.trim()
}

fn blocks(source: &str) -> Result<Vec<Block<'_>>, Left> {
    let mut out: Vec<Block<'_>> = Vec::new();
    let mut is_open = false;
    for line in source.lines().map(uncommented).filter(|line| !line.is_empty()) {
        if line == "}" && is_open {
            is_open = false;
        } else if is_open {
            out.last_mut().ok_or(SYNTAX)?.lines.push(line);
        } else {
            let head = line.strip_suffix('{').ok_or(SYNTAX)?;
            let mut words = head.split_whitespace();
            let (Some(kind), Some(name), None) = (words.next(), words.next(), words.next()) else { return Err(SYNTAX) };
            out.push(Block { kind, name, lines: Vec::new() });
            is_open = true;
        }
    }
    if is_open { Err(SYNTAX) } else { Ok(out) }
}

/// The parts of a text between commas that are in no bracket and in no text.
fn parted(source: &str) -> Vec<&str> {
    let (mut out, mut start, mut depth, mut is_text) = (Vec::new(), 0, 0_usize, false);
    for (at, own) in source.char_indices() {
        match own {
            '"' => is_text = !is_text,
            _ if is_text => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(source[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    let last = source[start..].trim();
    out.extend((!last.is_empty()).then_some(last));
    out
}

/// The place of the bracket that closes the first one of a text.
fn closed(source: &str) -> Option<usize> {
    let (mut depth, mut is_text) = (0_usize, false);
    for (at, own) in source.char_indices() {
        match own {
            '"' => is_text = !is_text,
            '(' if !is_text => depth += 1,
            ')' if !is_text => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// The attributes that a text has, one after another.
fn attributes(source: &str) -> Result<Vec<Attribute<'_>>, Left> {
    let mut out = Vec::new();
    let mut rest = source.trim();
    while !rest.is_empty() {
        let own = rest.trim_start_matches('@');
        let end = own.find(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '_').unwrap_or(own.len());
        let (name, after) = own.split_at(end);
        if name.is_empty() || own.len() == rest.len() {
            return Err(SYNTAX);
        }
        let mut given = Vec::new();
        rest = after.trim_start();
        if after.starts_with('(') {
            let end = closed(after).ok_or(SYNTAX)?;
            for part in parted(&after[1..end]) {
                let named = part.split_once(':').filter(|(name, _)| name.chars().all(|c| c.is_ascii_alphanumeric()));
                given.push(named.map_or((None, part), |(name, value)| (Some(name), value.trim())));
            }
            rest = after[end + 1..].trim_start();
        }
        out.push(Attribute { name, given });
    }
    Ok(out)
}

fn field(line: &str) -> Result<Field<'_>, Left> {
    let (name, rest) = line.split_once(char::is_whitespace).ok_or(SYNTAX)?;
    let rest = rest.trim_start();
    let (ty, rest) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let is_list = ty.ends_with("[]");
    let is_optional = ty.ends_with('?');
    let ty = ty.trim_end_matches("[]").trim_end_matches('?');
    Ok(Field { name, ty, is_optional, is_list, attributes: attributes(rest)? })
}

/// What is between the quotes of a text.
fn unquoted(own: &str) -> Option<&str> {
    own.strip_prefix('"')?.strip_suffix('"').filter(|own| !own.contains('\\'))
}

/// The names of `[a, b]`.
fn list(own: &str) -> Option<Vec<&str>> {
    let own = parted(own.strip_prefix('[')?.strip_suffix(']')?);
    own.iter().all(|name| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(own)
}

/// The name in the database of what has `@map` or `@@map`.
fn mapped<'t>(attributes: &[Attribute<'t>], name: &'t str) -> Result<&'t str, Left> {
    match attributes.iter().find(|own| own.name == "map") {
        Some(own) => own.first("name").and_then(unquoted).ok_or(SYNTAX),
        None => Ok(name),
    }
}

/// The type of a column by the one of its field.
fn kind(dialect: Dialect, ty: &str) -> Option<(Kind, &'static str)> {
    use Dialect::{Mysql, Postgres, Sqlite};
    Some(match (dialect, ty) {
        (Mysql, "String") => (Kind::Text, "varchar(191)"),
        (_, "String") => (Kind::Text, "text"),
        (Mysql, "Int") => (Kind::Integer, "int"),
        (_, "Int") => (Kind::Integer, "integer"),
        (Postgres, "Float") => (Kind::Float, "double precision"),
        (Mysql, "Float") => (Kind::Float, "double"),
        (Sqlite, "Float") => (Kind::Float, "real"),
        (Sqlite, "Boolean") => (Kind::Boolean, "integer"),
        (_, "Boolean") => (Kind::Boolean, "boolean"),
        (Postgres, "DateTime") => (Kind::Moment { has_zone: false }, "timestamp(3)"),
        (Mysql, "DateTime") => (Kind::Other, "datetime(3)"),
        (Sqlite, "DateTime") => (Kind::Other, "datetime"),
        (Postgres, "Json") => (Kind::Other, "jsonb"),
        (Mysql, "Json") => (Kind::Other, "json"),
        (Postgres | Mysql, "Decimal") => (Kind::Other, "decimal(65, 30)"),
        (Sqlite, "BigInt") => (Kind::Other, "integer"),
        (_, "BigInt") => (Kind::Other, "bigint"),
        (Postgres, "Bytes") => (Kind::Other, "bytea"),
        (Mysql, "Bytes") => (Kind::Other, "longblob"),
        (Sqlite, "Bytes") => (Kind::Other, "blob"),
        _ => return None,
    })
}

/// The type in SQL of `@db.VarChar(80)` and the like, with what the column has then.
fn native(own: &Attribute<'_>, kind: &Kind) -> Option<(Kind, String)> {
    let size = own.given.first().map(|(_, value)| format!("({value})")).unwrap_or_default();
    Some(match own.name {
        "db.VarChar" => (Kind::Text, format!("varchar{size}")),
        "db.Char" => (Kind::Text, format!("char{size}")),
        "db.Text" => (Kind::Text, "text".to_owned()),
        "db.Uuid" => (Kind::Text, "uuid".to_owned()),
        "db.SmallInt" => (Kind::Integer, "smallint".to_owned()),
        "db.Integer" => (Kind::Integer, "integer".to_owned()),
        "db.Timestamp" => (Kind::Moment { has_zone: false }, format!("timestamp{size}")),
        "db.Timestamptz" => (Kind::Moment { has_zone: true }, format!("timestamptz{size}")),
        "db.Decimal" => (kind.clone(), format!("decimal({})", parenthesized(own))),
        _ => return None,
    })
}

fn parenthesized(own: &Attribute<'_>) -> String {
    own.given.iter().map(|(_, value)| *value).collect::<Vec<_>>().join(", ")
}

/// Reads a schema.
pub fn schema(source: &str) -> Result<Schema, Left> {
    let blocks = blocks(source)?;
    let of = |kind: &'static str| blocks.iter().filter(move |own| own.kind == kind);
    let source = of("datasource").next().ok_or(PROVIDER)?;
    let option = |name: &str| {
        let own = source.lines.iter().filter_map(|line| line.split_once('='));
        own.map(|(own, value)| (own.trim(), value.trim())).find(|(own, _)| *own == name).map(|(_, value)| value)
    };
    let dialect = match option("provider").and_then(unquoted) {
        Some("postgresql" | "postgres") => Dialect::Postgres,
        Some("mysql") => Dialect::Mysql,
        Some("sqlite") => Dialect::Sqlite,
        _ => return Err(PROVIDER),
    };
    let url = match option("url") {
        // Prisma 7 has it in `prisma.config.ts`, which reads this variable.
        None => Url::Environment("DATABASE_URL".to_owned()),
        Some(own) => match own.strip_prefix("env(").and_then(|own| own.strip_suffix(')')) {
            Some(name) => Url::Environment(unquoted(name).ok_or(SYNTAX)?.to_owned()),
            None => Url::Written(unquoted(own).ok_or(SYNTAX)?.trim_start_matches("file:").to_owned()),
        },
    };
    let enums = of("enum").map(choices).collect::<Result<Vec<_>, _>>()?;
    if !enums.is_empty() && dialect != Dialect::Postgres {
        return Err(TYPE);
    }
    let names: Vec<&str> = of("model").map(|own| own.name).collect();
    let reading = Reading { dialect, enums: &enums, models: &names };
    let mut models = of("model").map(|own| reading.model(own)).collect::<Result<Vec<_>, _>>()?;
    let tables: Vec<Table> = models.iter().map(|own| own.table.clone()).collect();
    for (own, block) in models.iter_mut().zip(of("model")) {
        reading.keys(own, block, &tables, &blocks)?;
    }
    if blocks.iter().any(|own| !["datasource", "generator", "model", "enum"].contains(&own.kind)) {
        return Err(SYNTAX);
    }
    Ok(Schema { dialect, url, models, enums: enums.into_iter().map(|(name, own)| (name.to_owned(), own)).collect() })
}

/// An enum with the name it has in the schema. A value with another one in the database is not read.
fn choices<'t>(own: &Block<'t>) -> Result<(&'t str, Choices), Left> {
    let mut name = own.name;
    let mut values = Vec::new();
    for line in &own.lines {
        if line.starts_with("@@") {
            name = mapped(&attributes(line)?, own.name)?;
        } else if line.contains(char::is_whitespace) {
            return Err(TYPE);
        } else {
            values.push((*line).to_owned());
        }
    }
    Ok((own.name, Choices { name: name.to_owned(), values }))
}

/// Whether a model has a list of the model `name`.
fn has_list_of(own: &Block<'_>, name: &str) -> bool {
    own.lines.iter().filter_map(|line| field(line).ok()).any(|field| field.is_list && field.ty == name)
}

struct Reading<'t> {
    dialect: Dialect,
    enums: &'t [(&'t str, Choices)],
    models: &'t [&'t str],
}

/// Adds what the attributes of a line name to a table.
fn places(table: &Table, fields: &str) -> Result<Vec<usize>, Left> {
    let place = |name: &&str| table.columns.iter().position(|own| own.field == **name);
    list(fields).ok_or(SYNTAX)?.iter().map(place).collect::<Option<_>>().ok_or(SYNTAX)
}

/// The name that `map` gives to a key or an index. Its other arguments are `others`, where the one without a name is
/// empty: one that rt does not have in SQL leaves the schema.
fn key_name(own: &Attribute<'_>, others: &[&str]) -> Result<Option<String>, Left> {
    let is_known =
        |(name, _): &(Option<&str>, &str)| *name == Some("map") || others.contains(&name.unwrap_or_default());
    if !own.given.iter().all(is_known) {
        return Err(TYPE);
    }
    Ok(own.argument("map").and_then(unquoted).map(str::to_owned))
}

/// The name of a constraint: that of `map`, or the one of Prisma.
fn constraint(own: &Attribute<'_>, table: &Table, columns: &[usize], end: &str) -> String {
    let written = own.argument("map").and_then(unquoted).map(str::to_owned);
    written.unwrap_or_else(|| {
        let names: Vec<&str> = columns.iter().map(|at| table.columns[*at].name.as_str()).collect();
        format!("{}_{}_{end}", table.name, names.join("_"))
    })
}

impl Reading<'_> {
    /// A model without the keys of other tables.
    fn model(&self, own: &Block<'_>) -> Result<Model, Left> {
        let mut out = Model { table: Table { model: own.name.to_owned(), ..Table::default() }, ..Model::default() };
        let (whole, fields): (Vec<&str>, Vec<&str>) = own.lines.iter().partition(|line| line.starts_with("@@"));
        let whole = whole.into_iter().map(attributes).collect::<Result<Vec<_>, _>>()?;
        let whole: Vec<Attribute<'_>> = whole.into_iter().flatten().collect();
        mapped(&whole, own.name)?.clone_into(&mut out.table.name);
        out.table.has_unique_indexes = true;
        for line in fields {
            let field = field(line)?;
            if self.models.contains(&field.ty) {
                out.relations.push(field.name.to_owned());
                continue;
            }
            self.column(&field, &mut out)?;
        }
        for own in &whole {
            match own.name {
                "map" => {}
                "id" => {
                    out.table.primary_name = key_name(own, &["", "fields", "name"])?;
                    out.table.primary = places(&out.table, own.first("fields").ok_or(SYNTAX)?)?;
                }
                "unique" | "index" => {
                    let columns = places(&out.table, own.first("fields").ok_or(SYNTAX)?)?;
                    let is_unique = own.name == "unique";
                    key_name(own, if is_unique { &["", "fields", "name"] } else { &["", "fields"] })?;
                    let name = constraint(own, &out.table, &columns, if is_unique { "key" } else { "idx" });
                    let named = Named { name, columns };
                    if is_unique { out.table.uniques.push(named) } else { out.table.indexes.push(named) }
                }
                _ => return Err(TYPE),
            }
        }
        // MySQL has one name for the key of every table.
        let usual = || format!("{}_pkey", out.table.name);
        let written = out.table.primary_name.take();
        out.table.primary_name = (self.dialect != Dialect::Mysql).then(|| written.unwrap_or_else(usual));
        Ok(out)
    }

    fn column(&self, field: &Field<'_>, out: &mut Model) -> Result<(), Left> {
        if field.is_list {
            return Err(TYPE);
        }
        let choices = self.enums.iter().find(|(name, _)| *name == field.ty);
        let (mut kind, mut sql) = match choices {
            Some((_, own)) => (Kind::Choice(own.values.clone()), self.dialect.quoted(&own.name)),
            None => kind(self.dialect, field.ty).map(|(kind, sql)| (kind, sql.to_owned())).ok_or(TYPE)?,
        };
        let name = mapped(&field.attributes, field.name)?.to_owned();
        let at = out.table.columns.len();
        let mut default = None;
        for own in &field.attributes {
            match own.name {
                "map" => {}
                "id" => {
                    out.table.primary_name = key_name(own, &[])?;
                    out.table.primary.push(at);
                }
                "unique" => {
                    let name = key_name(own, &[])?.unwrap_or_else(|| format!("{}_{name}_key", out.table.name));
                    out.table.uniques.push(Named { name, columns: vec![at] });
                }
                "updatedAt" => drop(out.given.insert(field.name.to_owned(), Given::Updated)),
                "default" => match (own.first("value").ok_or(SYNTAX)?, self.dialect) {
                    ("autoincrement()", Dialect::Postgres) => "serial".clone_into(&mut sql),
                    ("autoincrement()", Dialect::Mysql) => sql += " auto_increment",
                    ("autoincrement()", Dialect::Sqlite) => sql += " primary key autoincrement",
                    ("now()", _) => {
                        // One that is new in each change is new in the first one too.
                        out.given.entry(field.name.to_owned()).or_insert(Given::Now);
                        default = Some("current_timestamp".to_owned());
                    }
                    ("uuid()" | "uuid(4)", _) => drop(out.given.insert(field.name.to_owned(), Given::Uuid)),
                    (value, _) => {
                        if value.ends_with(')') && !value.starts_with('"') {
                            out.given.insert(field.name.to_owned(), Given::Unknown);
                        } else {
                            default = Some(self.default(value, &kind)?);
                        }
                    }
                },
                _ => (kind, sql) = native(own, &kind).ok_or(TYPE)?,
            }
        }
        let (field, is_required) = (field.name.to_owned(), !field.is_optional);
        out.table.columns.push(Column { field, name, kind, sql, is_required, default });
        Ok(())
    }

    fn default(&self, value: &str, kind: &Kind) -> Result<String, Left> {
        if let Some(own) = unquoted(value) {
            return Ok(text(own));
        }
        match (kind, value) {
            (Kind::Choice(values), own) if values.iter().any(|value| value == own) => Ok(text(own)),
            (Kind::Boolean, "true" | "false") if self.dialect == Dialect::Sqlite => {
                Ok(i32::from(value == "true").to_string())
            }
            (Kind::Boolean, "true" | "false") => Ok(value.to_owned()),
            (Kind::Integer | Kind::Float, own) if own.parse::<f64>().is_ok() => Ok(own.to_owned()),
            _ => Err(TYPE),
        }
    }

    /// Adds the keys of `@relation(fields: […], references: […])`.
    fn keys(&self, own: &mut Model, block: &Block<'_>, tables: &[Table], all: &[Block<'_>]) -> Result<(), Left> {
        let table = own.table.clone();
        for line in block.lines.iter().filter(|line| !line.starts_with("@@")) {
            let field = field(line)?;
            if !self.models.contains(&field.ty) {
                continue;
            }
            let relation = field.attributes.iter().find(|own| own.name == "relation");
            let Some((relation, fields)) = relation.and_then(|own| Some((own, own.argument("fields")?))) else {
                if field.is_list && all.iter().any(|own| own.name == field.ty && has_list_of(own, block.name)) {
                    // Two lists of each other have a table that the client makes.
                    return Err(RELATION);
                }
                continue;
            };
            let to = tables.iter().find(|own| own.model == field.ty).ok_or(SYNTAX)?;
            let columns = places(&table, fields)?;
            let others = places(to, relation.argument("references").ok_or(SYNTAX)?)?;
            let name = constraint(relation, &table, &columns, "fkey");
            let action = |name: &str, other: &'static str| {
                Ok(match relation.argument(name) {
                    None => other,
                    Some("Cascade") => "cascade",
                    Some("Restrict") => "restrict",
                    Some("NoAction") => "no action",
                    Some("SetNull") => "set null",
                    Some("SetDefault") => "set default",
                    Some(_) => return Err(SYNTAX),
                })
            };
            let on_delete = action("onDelete", if field.is_optional { "set null" } else { "restrict" })?;
            let on_update = action("onUpdate", "cascade")?;
            own.table.foreign.push(Foreign {
                own: Named { name, columns },
                table: to.name.clone(),
                columns: others.iter().map(|at| to.columns[*at].name.clone()).collect(),
                actions: format!(" on delete {on_delete} on update {on_update}"),
            });
        }
        Ok(())
    }
}
