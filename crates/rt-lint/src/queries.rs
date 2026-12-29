//! The queries of a module, in the pieces that their text is made of (036 FR-013). `rt sql prepare` asks the database
//! about each one, and a query with a piece that is known only while the program runs has no text to ask about.

use rtc_diag::Span;
use rtc_swc::ast::{CallExpr, Callee, Expr, TaggedTpl, Tpl};
use rtc_types::intern::{Type, TypeId};

use crate::module::{Module, bare};
use crate::names::member_name;

/// A piece of the text of a query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// What the program writes.
    Text(String),
    /// A parameter, with its type when the module says it.
    Value(Option<TypeId>),
    /// The name of a table or of a column.
    Name(String),
}

/// A query whose text the module says whole.
#[derive(Clone, Debug)]
pub struct Query {
    /// Its pieces.
    pub pieces: Vec<Piece>,
    /// Where it is.
    pub span: Span,
    /// The type of its rows, when the program writes it.
    pub row: Option<TypeId>,
}

/// Those of a module, in the order of its text.
pub fn queries(module: &Module<'_>) -> Vec<Query> {
    let query = |expr: &&Expr| {
        let Expr::TaggedTpl(query) = expr else { return None };
        let pieces = is_sql(module, query).then(|| pieces(module, query).ok())??;
        let given = query.type_params.as_ref();
        let arguments = module.program.type_arguments_at(module.file.file, query.span);
        let row = given.and(arguments).and_then(|given| given.arguments.first().copied());
        Some(Query { pieces, span: module.place(query.span), row })
    };
    module.nodes.exprs.iter().filter_map(query).collect()
}

/// The pieces of a query, or the value of it whose text changes while the program runs.
pub fn pieces<'q>(module: &Module<'_>, query: &'q TaggedTpl) -> Result<Vec<Piece>, &'q Expr> {
    let mut out = Vec::new();
    template(module, &query.tpl, &mut out)?;
    Ok(out)
}

fn template<'q>(module: &Module<'_>, template: &'q Tpl, out: &mut Vec<Piece>) -> Result<(), &'q Expr> {
    for (at, part) in template.quasis.iter().enumerate() {
        out.push(Piece::Text(part.cooked.as_ref().and_then(|text| text.as_str()).unwrap_or_default().to_owned()));
        if let Some(value) = template.exprs.get(at) {
            fragment(module, value, out).ok_or(&**value)?;
        }
    }
    Ok(())
}

/// Adds what a value of a query is in its text: a parameter, or a fragment that the module writes whole.
fn fragment(module: &Module<'_>, value: &Expr, out: &mut Vec<Piece>) -> Option<()> {
    match module.held(value) {
        Expr::TaggedTpl(tagged) if function_of_sql(module, &tagged.tag) == Some("fragment") => {
            template(module, &tagged.tpl, out).ok()
        }
        Expr::Call(call) => match called(module, call) {
            Some(function) => of_function(module, function, call, out),
            None => parameter(module, value, out),
        },
        _ => parameter(module, value, out),
    }
}

/// Adds what a function of `sql` writes in the text.
fn of_function(module: &Module<'_>, function: &str, call: &CallExpr, out: &mut Vec<Piece>) -> Option<()> {
    let first = argument(module, call, 0)?;
    match function {
        "id" => out.push(Piece::Name(module.constant_text(first)?)),
        "join" => {
            let Expr::Array(parts) = first else { return None };
            let mut separator = Vec::new();
            fragment(module, argument(module, call, 1)?, &mut separator)?;
            for (at, part) in parts.elems.iter().flatten().enumerate() {
                if at > 0 {
                    out.extend_from_slice(&separator);
                }
                fragment(module, &part.expr, out).filter(|()| part.spread.is_none())?;
            }
        }
        // The database says the same of a list of one value and of the others.
        "in" => {
            let item = module.type_of(first).and_then(|values| match module.program.types.get(values) {
                Type::Array { element, .. } => Some(*element),
                _ => None,
            });
            out.extend([Piece::Text("(".into()), Piece::Value(item), Piece::Text(")".into())]);
        }
        "values" => {
            let Expr::Array(columns) = argument(module, call, 1)? else { return None };
            out.push(Piece::Text("values (".into()));
            for (at, column) in columns.elems.iter().flatten().enumerate() {
                module.constant_text(&column.expr).filter(|_| column.spread.is_none())?;
                out.extend([Piece::Text(if at > 0 { ", " } else { "" }.into()), Piece::Value(None)]);
            }
            out.push(Piece::Text(")".into()));
        }
        _ => return None,
    }
    Some(())
}

fn parameter(module: &Module<'_>, value: &Expr, out: &mut Vec<Piece>) -> Option<()> {
    let is_fragment = module.type_name(value).split(|c: char| !is_word(c)).any(|name| name == "SqlFragment");
    out.push(Piece::Value(module.type_of(value)));
    (!is_fragment).then_some(())
}

fn argument<'e>(module: &Module<'e>, call: &'e CallExpr, at: usize) -> Option<&'e Expr> {
    call.args.get(at).filter(|argument| argument.spread.is_none()).map(|argument| module.held(&argument.expr))
}

fn called<'e>(module: &Module<'_>, call: &'e CallExpr) -> Option<&'e str> {
    let Callee::Expr(callee) = &call.callee else { return None };
    function_of_sql(module, callee)
}

/// The name of a function of `sql`: `fragment` in `sql.fragment` and in `db.sql.fragment`.
fn function_of_sql<'e>(module: &Module<'_>, function: &'e Expr) -> Option<&'e str> {
    let Expr::Member(member) = bare(function) else { return None };
    is_sql_name(module, &member.obj).then(|| member_name(&member.prop))?
}

/// Whether a template is one of `sql`.
pub fn is_sql(module: &Module<'_>, query: &TaggedTpl) -> bool {
    is_sql_name(module, &query.tag)
}

fn is_sql_name(module: &Module<'_>, tag: &Expr) -> bool {
    module.is_from(tag, "rt:sql", "sql")
        || matches!(bare(tag), Expr::Member(member) if member_name(&member.prop) == Some("sql"))
}

pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
