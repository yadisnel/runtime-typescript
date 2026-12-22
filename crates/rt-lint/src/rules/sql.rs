//! `lint::sql-select-star`, `select *` in a query with the type of its row, and `lint::sql-unchecked`, a query whose text
//! the module does not say.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{Callee, Expr, TaggedTpl};
use rtc_swc::common::Spanned;

use crate::module::{Module, bare, offset};
use crate::names::member_name;

/// The typed queries that ask for every column.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for expr in &module.nodes.exprs {
        if let Expr::TaggedTpl(query) = expr
            && query.type_params.is_some()
            && is_sql(module, query)
        {
            // A value of the program is a parameter of the query, never a `*`.
            let text = query.tpl.quasis.iter().map(|part| part.raw.as_str()).collect::<Vec<_>>().join("?");
            if asks_for_all(&text) {
                let start = offset(query.tpl.span.lo);
                let span = module.span(start, offset(query.tpl.span.hi));
                let message = "the query asks for every column of the table";
                out.push(Code::LintSqlSelectStar.diagnostic(message).at(span, "write the columns"));
            }
        }
    }
}

/// The queries with a part that is known only while the program runs.
pub fn unchecked(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for expr in &module.nodes.exprs {
        if let Expr::TaggedTpl(query) = expr
            && is_sql(module, query)
            && let Some(part) = query.tpl.exprs.iter().find(|value| !is_static(module, value))
        {
            let message = "`rt sql prepare` cannot check this query";
            let label = "this part of its text changes while the program runs";
            out.push(module.finding(Code::LintSqlUnchecked, message, part.span(), label));
        }
    }
}

/// Whether a value of a query leaves its text the same: a parameter, or a fragment that the module writes whole.
fn is_static(module: &Module<'_>, value: &Expr) -> bool {
    match module.held(value) {
        Expr::TaggedTpl(tagged) if function_of_sql(module, &tagged.tag) == Some("fragment") => {
            tagged.tpl.exprs.iter().all(|value| is_static(module, value))
        }
        Expr::Call(call) => {
            let Callee::Expr(callee) = &call.callee else { return !is_fragment(module, value) };
            let arg = |at: usize| call.args.get(at).map(|arg| module.held(&arg.expr));
            match function_of_sql(module, callee) {
                Some("id") => arg(0).is_some_and(|name| module.is_constant(name)),
                Some("join") => {
                    let parts = arg(0).is_some_and(|parts| match parts {
                        Expr::Array(parts) => {
                            let mut parts = parts.elems.iter().flatten();
                            parts.all(|part| part.spread.is_none() && is_static(module, &part.expr))
                        }
                        _ => false,
                    });
                    parts && arg(1).is_some_and(|separator| is_static(module, separator))
                }
                Some("values" | "in") => true,
                _ => !is_fragment(module, value),
            }
        }
        _ => !is_fragment(module, value),
    }
}

/// Whether the type of a value has fragments in it.
fn is_fragment(module: &Module<'_>, value: &Expr) -> bool {
    module.type_name(value).split(|c: char| !is_word(c)).any(|name| name == "SqlFragment")
}

/// The name of a function of `sql`: `fragment` in `sql.fragment` and in `db.sql.fragment`.
fn function_of_sql<'e>(module: &Module<'_>, function: &'e Expr) -> Option<&'e str> {
    let Expr::Member(member) = bare(function) else { return None };
    is_sql_name(module, &member.obj).then(|| member_name(&member.prop))?
}

fn is_sql(module: &Module<'_>, query: &TaggedTpl) -> bool {
    is_sql_name(module, &query.tag)
}

fn is_sql_name(module: &Module<'_>, tag: &Expr) -> bool {
    module.is_from(tag, "rt:sql", "sql")
        || matches!(bare(tag), Expr::Member(member) if member_name(&member.prop) == Some("sql"))
}

/// Whether a query selects `*` or `table.*`.
fn asks_for_all(query: &str) -> bool {
    let tokens = tokens(query);
    let is = |at: usize, word: &str| tokens.get(at).is_some_and(|token| token.eq_ignore_ascii_case(word));
    (0..tokens.len()).filter(|at| is(*at, "*")).any(|star| {
        // `t.*` starts at the name of the table.
        let start = if star >= 2 && is(star - 1, ".") { star - 2 } else { star };
        let after = |word: &str| start > 0 && is(start - 1, word);
        after("select") || after(",") || ((after("distinct") || after("all")) && start > 1 && is(start - 2, "select"))
    })
}

/// The words and the signs of a query, without its texts and its comments.
fn tokens(query: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = query.trim_start();
    while let Some(first) = rest.chars().next() {
        let length = match first {
            '\'' | '"' => rest[1..].find(first).map_or(rest.len(), |end| end + 2),
            '-' if rest.starts_with("--") => rest.find('\n').unwrap_or(rest.len()),
            '/' if rest.starts_with("/*") => rest.find("*/").map_or(rest.len(), |end| end + 2),
            c if is_word(c) => rest.find(|c| !is_word(c)).unwrap_or(rest.len()),
            c => c.len_utf8(),
        };
        let (token, after) = rest.split_at(length);
        if !token.starts_with("--") && !token.starts_with("/*") {
            out.push(token);
        }
        rest = after.trim_start();
    }
    out
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
    use super::asks_for_all;

    #[test]
    fn a_star_counts_only_as_a_column() {
        for query in ["select * from t", "select all * from t", "select a, t.* from t", "select /* c */ \"T\".* from t"]
        {
            assert!(asks_for_all(query), "{query}");
        }
        for query in ["select count(*) from t", "select a * b from t", "select 1 -- select *", "select 'x, *'", "*", ""]
        {
            assert!(!asks_for_all(query), "{query}");
        }
    }
}
