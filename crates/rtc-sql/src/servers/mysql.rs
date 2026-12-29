//! What MySQL and MariaDB say of a query, which needs no other query, and what a database of theirs has.

use super::{Connection, Described, Shape};
use crate::diff::Definition;
use crate::records::Column;
use crate::scratch::Refused;

pub(super) const VERSION: &str = "select version()";

pub(super) const TABLES: &str = "select t.table_name, c.column_name, c.column_type, \
     if(c.is_nullable = 'YES', 'true', 'false') from information_schema.tables t join information_schema.columns c \
     on c.table_schema = t.table_schema and c.table_name = t.table_name \
     where t.table_schema = database() and t.table_type = 'BASE TABLE' \
     order by binary t.table_name, c.ordinal_position";

pub(super) fn named(described: Described) -> (Vec<String>, Vec<Column>) {
    let columns = described.columns.into_iter().filter_map(|shape| match shape {
        Shape::MySql(name, kind, is_nullable) => Some(Column { name, kind, is_nullable }),
        Shape::Postgres(..) => None,
    });
    // A parameter of MySQL takes a value of any type.
    (vec![String::new(); described.parameters.len()], columns.collect())
}

/// The kind and the name of what has a statement of its own.
const NAMED: &str = "select 'table' as kind, table_name as name from information_schema.tables \
     where table_schema = database() and table_type = 'BASE TABLE' \
     union all select lower(routine_type), routine_name from information_schema.routines \
     where routine_schema = database() order by 1, 2";

/// The views and the triggers, as the kind, the table, the name and the text. The server writes the name of the
/// database before those of the tables of a view.
const TEXTS: &str = "select 'view' as kind, '' as of_table, table_name as name, concat('create view `', \
     replace(table_name, '`', '``'), '` as ', replace(view_definition, concat('`', database(), '`.'), '')) as text, \
     0 as place from information_schema.views where table_schema = database() \
     union all select 'trigger', event_object_table, trigger_name, concat('create trigger `', \
     replace(trigger_name, '`', '``'), '` ', lower(action_timing), ' ', lower(event_manipulation), ' on `', \
     replace(event_object_table, '`', '``'), '` for each row ', action_statement), action_order \
     from information_schema.triggers where trigger_schema = database() order by 1, 2, 5, 3";

/// The statement of a routine without the account that made it.
fn without_owner(text: &str) -> String {
    let start = [" FUNCTION ", " PROCEDURE "].iter().filter_map(|word| text.find(word)).min();
    start.map_or_else(|| text.to_owned(), |at| format!("CREATE{}", &text[at..]))
}

/// MySQL keeps the `;` after a routine or a trigger as a part of it.
fn without_end(one: Definition) -> Definition {
    let text = one.text.trim_end_matches(|last: char| last == ';' || last.is_whitespace()).to_owned();
    Definition { text, ..one }
}

/// What the database of `connection` has.
pub(super) fn schema(connection: &mut impl Connection) -> Result<Vec<Definition>, Refused> {
    let mut out = Vec::new();
    for row in connection.rows(NAMED)? {
        let Ok([kind, name]) = <[String; 2]>::try_from(row) else { continue };
        let query = format!("show create {kind} `{}`", name.replace('`', "``"));
        let is_table = kind == "table";
        let row = connection.rows(&query)?.into_iter().next().unwrap_or_default();
        // Before the statement of a routine there is the mode of its session.
        let text = row.into_iter().nth(if is_table { 1 } else { 2 }).unwrap_or_default();
        let text = if is_table { text } else { without_owner(&text) };
        out.push(Definition { kind, name, table: String::new(), text });
    }
    let texts = connection.rows(TEXTS)?.into_iter();
    out.extend(texts.filter_map(|row| Definition::of_row(row.into_iter().take(4).collect())));
    Ok(out.into_iter().map(without_end).collect())
}
