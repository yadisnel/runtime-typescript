//! What the catalog of PostgreSQL says that a database has, for `rt sql diff` (FR-015).

use super::Connection;
use crate::diff::Definition;
use crate::diff::postgres::{Column, Schema};
use crate::scratch::Refused;

/// The condition of what is neither of the server nor of an extension, for an object of the schema `n`.
macro_rules! own {
    ($object:literal) => {
        concat!(
            "n.nspname !~ '^pg_' and n.nspname <> 'information_schema' and not exists (select 1 from pg_depend o \
             where o.objid = ",
            $object,
            ".oid and o.deptype = 'e')"
        )
    };
}

/// The name of something of the schema `n`, which is not written when it is `public`.
macro_rules! named {
    ($name:literal) => {
        concat!(
            "case when n.nspname = 'public' then '' else quote_ident(n.nspname) || '.' end || quote_ident(",
            $name,
            ")"
        )
    };
}

/// Each query gives the kind, the table, the name and the text of what it finds, in the order that makes them again.
const DEFINITIONS: [&str; 10] = [
    concat!(
        "select 'schema', '', quote_ident(n.nspname), '' from pg_namespace n where n.nspname <> 'public' and ",
        own!("n"),
        " order by n.oid"
    ),
    "select 'extension', '', quote_ident(e.extname), '' from pg_extension e where e.extname <> 'plpgsql' order by e.oid",
    concat!(
        "select 'type', '', ",
        named!("t.typname"),
        ", 'enum (' || string_agg(quote_literal(l.enumlabel), ', ' order by l.enumsortorder) || ')' \
         from pg_type t join pg_namespace n on n.oid = t.typnamespace join pg_enum l on l.enumtypid = t.oid where ",
        own!("t"),
        " group by t.oid, n.nspname, t.typname order by t.oid"
    ),
    concat!(
        "select 'sequence', '', ",
        named!("c.relname"),
        ", format('as %s increment by %s minvalue %s maxvalue %s start with %s cache %s %s', \
         format_type(s.seqtypid, null), s.seqincrement, s.seqmin, s.seqmax, s.seqstart, s.seqcache, \
         case when s.seqcycle then 'cycle' else 'no cycle' end) \
         from pg_sequence s join pg_class c on c.oid = s.seqrelid join pg_namespace n on n.oid = c.relnamespace \
         where not exists (select 1 from pg_depend d where d.objid = c.oid and d.deptype in ('a', 'i') \
         and d.refobjsubid > 0) and ",
        own!("c"),
        " order by c.oid"
    ),
    concat!(
        "select 'table', '', ",
        named!("c.relname"),
        ", case when c.relispartition then 'partition of ' || (select p.inhparent::regclass::text from pg_inherits p \
         where p.inhrelid = c.oid) || ' ' || pg_get_expr(c.relpartbound, c.oid) \
         when c.relkind = 'p' then 'partition by ' || pg_get_partkeydef(c.oid) else '' end \
         from pg_class c join pg_namespace n on n.oid = c.relnamespace where c.relkind in ('r', 'p') and ",
        own!("c"),
        " order by c.oid"
    ),
    concat!(
        "select 'constraint', ",
        named!("c.relname"),
        ", quote_ident(k.conname), pg_get_constraintdef(k.oid) \
         from pg_constraint k join pg_class c on c.oid = k.conrelid join pg_namespace n on n.oid = c.relnamespace \
         where k.contype in ('p', 'u', 'c', 'x', 'f') and k.conparentid = 0 and k.coninhcount = 0 and ",
        own!("c"),
        " order by k.contype = 'f', k.oid"
    ),
    concat!(
        "select 'index', ",
        named!("t.relname"),
        ", ",
        named!("c.relname"),
        ", pg_get_indexdef(c.oid) from pg_index i join pg_class c on c.oid = i.indexrelid \
         join pg_class t on t.oid = i.indrelid join pg_namespace n on n.oid = c.relnamespace \
         where not c.relispartition and t.relkind in ('r', 'p', 'm') \
         and not exists (select 1 from pg_constraint k where k.conindid = c.oid and k.contype in ('p', 'u', 'x')) and ",
        own!("t"),
        " order by c.oid"
    ),
    concat!(
        "select k.kind, '', ",
        named!("c.relname"),
        ", 'create ' || k.kind || ' ' || ",
        named!("c.relname"),
        " || ' as ' || rtrim(pg_get_viewdef(c.oid), ';') from pg_class c join pg_namespace n on n.oid = c.relnamespace \
         join (values ('v', 'view'), ('m', 'materialized view')) as k(relkind, kind) on k.relkind = c.relkind::text \
         where ",
        own!("c"),
        " order by c.oid"
    ),
    concat!(
        "select 'routine', '', ",
        named!("p.proname"),
        " || '(' || pg_get_function_identity_arguments(p.oid) || ')', rtrim(pg_get_functiondef(p.oid), E'\\n') \
         from pg_proc p join pg_namespace n on n.oid = p.pronamespace where p.prokind in ('f', 'p') and ",
        own!("p"),
        " order by p.oid"
    ),
    concat!(
        "select 'trigger', ",
        named!("c.relname"),
        ", quote_ident(g.tgname), pg_get_triggerdef(g.oid) from pg_trigger g \
         join pg_class c on c.oid = g.tgrelid join pg_namespace n on n.oid = c.relnamespace \
         where not g.tgisinternal and g.tgparentid = 0 and ",
        own!("c"),
        " order by g.oid"
    ),
];

/// The table, the name, the type, the value, the identity, how it is generated and `true` when it is not null, of each
/// column. The type of one that `serial` made is `serial`, whose sequence comes with it.
const COLUMNS: &str = concat!(
    "select ",
    named!("c.relname"),
    ", quote_ident(a.attname), case when s.is_serial then case a.atttypid \
     when 20 then 'bigserial' when 21 then 'smallserial' else 'serial' end \
     else format_type(a.atttypid, a.atttypmod) || case when a.attcollation not in (0, t.typcollation) \
     then ' collate ' || a.attcollation::regcollation::text else '' end end, \
     case when s.is_serial then '' else coalesce(pg_get_expr(d.adbin, d.adrelid), '') end, \
     a.attidentity::text, a.attgenerated::text, a.attnotnull::text \
     from pg_class c join pg_namespace n on n.oid = c.relnamespace join pg_attribute a on a.attrelid = c.oid \
     join pg_type t on t.oid = a.atttypid left join pg_attrdef d on d.adrelid = c.oid and d.adnum = a.attnum \
     cross join lateral (select a.atttypid in (20, 21, 23) and a.attidentity = '' \
     and coalesce(pg_get_expr(d.adbin, d.adrelid), '') like 'nextval(%' \
     and pg_get_serial_sequence(format('%I.%I', n.nspname, c.relname), a.attname) is not null as is_serial) s \
     where c.relkind in ('r', 'p') and not c.relispartition and a.attnum > 0 and not a.attisdropped and ",
    own!("c"),
    " order by c.oid, a.attnum"
);

/// What the database of `connection` has.
pub(super) fn schema(connection: &mut impl Connection) -> Result<Schema, Refused> {
    let mut definitions = Vec::new();
    for query in DEFINITIONS {
        definitions.extend(connection.rows(query)?.into_iter().filter_map(Definition::of_row));
    }
    let columns = connection.rows(COLUMNS)?.into_iter().filter_map(|row| {
        let [table, name, kind, value, identity, generated, not_null] = <[String; 7]>::try_from(row).ok()?;
        Some(Column { table, name, kind, value, identity, generated, is_required: not_null == "true" })
    });
    Ok(Schema { columns: columns.collect(), definitions })
}

#[cfg(test)]
mod tests {
    use super::{COLUMNS, DEFINITIONS};

    #[test]
    fn the_brackets_and_the_quotes_of_each_query_are_closed() {
        for query in DEFINITIONS.into_iter().chain([COLUMNS]) {
            let words = crate::words::words(query);
            let count = |sign: &str| words.iter().filter(|word| **word == sign).count();
            assert_eq!(count("("), count(")"), "{query}");
            assert_eq!(query.matches('\'').count() % 2, 0, "{query}");
        }
    }
}
