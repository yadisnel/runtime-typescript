//! The types of the tables of a database, one for the rows of each (`rt sql schema`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::infer::Field;
use crate::kinds::{Dialect, Kind, kinds_of};
use crate::scratch::{Table, TableColumn};

/// The table where rt notes the migrations, which is not of the program.
const OF_MIGRATIONS: &str = "rt_migrations";

/// The file of `std/` that declares a type, which the rows of a query name because `rt:sql` has it in any program.
fn file_of(kind: &Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Decimal => "num/decimal.ts",
        Kind::Bytes => "bytes/bytes.ts",
        Kind::Timestamp => "time/timestamp.ts",
        Kind::PlainDate | Kind::PlainTime | Kind::PlainDateTime => "time/plain.ts",
        Kind::Array(item) => return file_of(item),
        _ => return None,
    })
}

/// The type of the rows of a query, whose types of modules are `import("rt:<file of std>").Name`; none when it has a
/// type that `rt:sql` does not use.
#[must_use]
pub fn row_type(fields: &[Field]) -> Option<String> {
    let mut out = "{ ".to_owned();
    for Field { name, kind, is_nullable } in fields {
        let shown = match file_of(kind) {
            Some(file) => format!("import(\"rt:{file}\").{kind}"),
            None if module_of(kind).is_some() => return None,
            None => kind.to_string(),
        };
        let _ = write!(out, "{}: {shown}{}; ", field_name(name), if *is_nullable { " | null" } else { "" });
    }
    Some(out + "}")
}

/// The module that exports a type, and the name that the module gives it.
fn module_of(kind: &Kind) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        Kind::Decimal => ("rt:num", "decimal"),
        Kind::Bytes => ("rt:bytes", "Bytes"),
        Kind::Timestamp => ("rt:time", "Timestamp"),
        Kind::PlainDate => ("rt:time", "PlainDate"),
        Kind::PlainTime => ("rt:time", "PlainTime"),
        Kind::PlainDateTime => ("rt:time", "PlainDateTime"),
        Kind::Json => ("rt:json", "JsonValue"),
        Kind::Array(item) => return module_of(item),
        _ => return None,
    })
}

/// `users_by-day` as the name of a type, `UsersByDay`.
fn type_name(table: &str) -> String {
    let words = table.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
    let capital = |word: &str| {
        let mut chars = word.chars();
        chars.next().map(|first| first.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default()
    };
    let name: String = words.map(capital).collect();
    if name.starts_with(|c: char| c.is_alphabetic()) { name } else { format!("Table{name}") }
}

fn field_name(column: &str) -> String {
    let is_name =
        column.chars().all(|c| c.is_alphanumeric() || c == '_') && !column.starts_with(|c: char| c.is_numeric());
    if is_name && !column.is_empty() {
        return column.to_owned();
    }
    rt_json_core::to_string(&rt_json_core::Value::from(column)).unwrap_or_default()
}

/// The file with the types of `tables`.
#[must_use]
pub fn types_of(tables: &[Table], dialect: Dialect) -> String {
    let mut imports: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut taken = BTreeSet::new();
    let mut types = String::new();
    for table in tables.iter().filter(|table| table.name != OF_MIGRATIONS) {
        let mut name = type_name(&table.name);
        while !taken.insert(name.clone()) {
            name.push('_');
        }
        let _ = write!(types, "\n/** A row of `{}`. */\nexport interface {name} {{\n", table.name);
        for TableColumn { name, kind, is_nullable } in &table.columns {
            let kind = kinds_of(dialect, kind).and_then(|kinds| kinds.into_iter().next());
            if let Some((module, name)) = kind.as_ref().and_then(module_of) {
                imports.entry(module).or_default().insert(name);
            }
            // A type that no type of a program holds has to be cast in the query, and `unknown` says so there.
            let shown = kind.map_or("unknown".to_owned(), |kind| kind.to_string());
            let null = if *is_nullable && shown != "unknown" { " | null" } else { "" };
            let _ = writeln!(types, "  {}: {shown}{null};", field_name(name));
        }
        types.push_str("}\n");
    }
    let mut out = "// Written by `rt sql schema` from `migrations/`.\n".to_owned();
    if !imports.is_empty() {
        out.push('\n');
    }
    for (module, names) in imports {
        let names: Vec<&str> = names.into_iter().collect();
        let _ = writeln!(out, "import type {{ {} }} from \"{module}\";", names.join(", "));
    }
    out + &types
}
