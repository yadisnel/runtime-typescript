//! What the catalog of PostgreSQL says of the numbers that describe a query.

use std::fmt::Write as _;

use super::{Connection, Described, Shape};
use crate::outer::Outer;
use crate::records::Column;
use crate::scratch::Refused;

pub(super) const VERSION: &str = "select current_setting('server_version')";

/// The expression with the name of the type that a program sees. The values of an enumeration are texts, and a domain is
/// the type under it.
fn name_of(kind: &str, size: &str) -> String {
    format!(
        "(with recursive base as (select {kind} as kind, {size} as size union all \
         select d.typbasetype, d.typtypmod from base join pg_type d on d.oid = base.kind where d.typtype = 'd') \
         select case when t.typtype = 'e' then 'text' else format_type(base.kind, base.size) end \
         from base join pg_type t on t.oid = base.kind where t.typtype <> 'd')"
    )
}

/// The query that gives the columns of the tables of the program.
pub(super) fn tables() -> String {
    format!(
        "select c.relname::text, a.attname::text, {}, (not a.attnotnull)::text \
         from pg_class c join pg_namespace n on n.oid = c.relnamespace \
         join pg_attribute a on a.attrelid = c.oid where c.relkind in ('r', 'p') and a.attnum > 0 \
         and not a.attisdropped and n.nspname !~ '^pg_' and n.nspname <> 'information_schema' \
         order by c.relname::text collate \"C\", n.nspname, a.attnum",
        name_of("a.atttypid", "a.atttypmod")
    )
}

/// The names of the types of the parameters and of the columns. Of an expression the server does not say whether it can
/// be `NULL`, and nothing is said against its field.
pub(super) fn named(
    connection: &mut impl Connection,
    text: &str,
    described: &Described,
) -> Result<(Vec<String>, Vec<Column>), Refused> {
    let parameters = described.parameters.iter().map(|kind| (*kind, 0, 0));
    let columns: Vec<(&String, (u32, u32, i16))> = described
        .columns
        .iter()
        .filter_map(|shape| match shape {
            Shape::Postgres(name, kind, table, place) => Some((name, (*kind, *table, *place))),
            Shape::MySql(..) => None,
        })
        .collect();
    let all: Vec<(u32, u32, i16)> = parameters.chain(columns.iter().map(|(_, numbers)| *numbers)).collect();
    if all.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let rows = connection.rows(&catalog(&all))?;
    let (first, rest) = rows.split_at_checked(described.parameters.len()).unwrap_or((&rows, &[]));
    let cell = |row: &Vec<String>, at: usize| row.get(at).cloned().unwrap_or_default();
    let outer = Outer::of(text);
    let column = |((name, _), row): (&(&String, _), &Vec<String>)| Column {
        name: (*name).clone(),
        kind: cell(row, 0),
        is_nullable: cell(row, 2) == "true" || (!cell(row, 1).is_empty() && outer.has(&cell(row, 1))),
    };
    Ok((first.iter().map(|row| cell(row, 0)).collect(), columns.iter().zip(rest).map(column).collect()))
}

/// The query that gives, for each type with a table and a place there, the name of the type, that of the table and
/// whether the column can be `NULL`.
fn catalog(all: &[(u32, u32, i16)]) -> String {
    let mut values = String::new();
    for (at, (kind, table, place)) in all.iter().enumerate() {
        let comma = if at == 0 { "" } else { ", " };
        let _ = write!(values, "{comma}({at}, {kind}::oid, {table}::oid, {place}::int2)");
    }
    format!(
        "select coalesce({}, ''), coalesce(c.relname::text, ''), \
         coalesce(not a.attnotnull, false)::text from (values {values}) as k(at, kind, tab, place) \
         left join pg_class c on c.oid = k.tab \
         left join pg_attribute a on a.attrelid = k.tab and a.attnum = k.place order by k.at",
        name_of("k.kind", "null::int4")
    )
}
