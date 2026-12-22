//! `textDocument/inlayHint`: the types nobody writes and the names of the parameters of a call.

use rt_json_core::Value;
use rtc_diag::source_map::LineIndex;
use rtc_swc::ast::{Decl, Expr, Lit, Pat, VarDeclarator};
use rtc_syntax::walk::{self, Visit};

use crate::calls::{calls, signatures};
use crate::handlers::UriOf;
use crate::language::Asked;
use crate::message::object;
use crate::names::{Place, Units};
use crate::overlay::{bytes, position};
use crate::server::Refusal;
use crate::types::declared_type;

/// The `InlayHintKind` of a type and of a parameter.
const TYPE: i64 = 1;
const PARAMETER: i64 = 2;

/// The longest type a hint writes.
const LONGEST: usize = 40;

/// The variables without an annotation, by where their names are.
#[derive(Default)]
struct Untyped(Vec<Place>);

/// Whether a value says its type by itself: a literal, a `new` or a function.
fn is_plain(init: &Expr) -> bool {
    match init {
        Expr::Lit(lit) => !matches!(lit, Lit::Null(_)),
        Expr::Tpl(_) | Expr::New(_) | Expr::Arrow(_) | Expr::Fn(_) | Expr::Class(_) | Expr::TsAs(_) => true,
        Expr::Unary(unary) => is_plain(&unary.arg),
        _ => false,
    }
}

impl Untyped {
    fn declarator(&mut self, declarator: &VarDeclarator) {
        if let Pat::Ident(name) = &declarator.name
            && name.type_ann.is_none()
            && !declarator.init.as_deref().is_some_and(is_plain)
        {
            self.0.push(Place::of(0, &name.id));
        }
    }
}

impl<'a> Visit<'a> for Untyped {
    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::Var(var) = decl {
            var.decls.iter().for_each(|declarator| self.declarator(declarator));
        }
        walk::walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Arrow(arrow) = expr {
            let names =
                arrow.params.iter().filter_map(|pat| if let Pat::Ident(name) = pat { Some(name) } else { None });
            self.0.extend(names.filter(|name| name.type_ann.is_none()).map(|name| Place::of(0, &name.id)));
        }
        walk::walk_expr(self, expr);
    }
}

/// Whether an argument needs the name of its parameter: a literal does, a name or a call says what it is.
fn is_bare(argument: &Expr) -> bool {
    match argument {
        Expr::Lit(_) | Expr::Object(_) | Expr::Array(_) => true,
        Expr::Unary(unary) => is_bare(&unary.arg),
        _ => false,
    }
}

/// `textDocument/inlayHint`.
///
/// # Errors
///
/// When the parameters have no range.
pub fn answer(asked: Asked<'_>, params: &Value, _: UriOf<'_>) -> Result<Value, Refusal> {
    let index = LineIndex::new(&asked.project.sources[asked.source].text);
    let range = params.get("range").and_then(|range| bytes(&index, range)).ok_or_else(Refusal::parameters)?;
    let Some(analysis) = &asked.project.analysis else { return Ok(Value::Null) };
    let units = Units::of(analysis);
    let Some(unit) = units.0.get(&asked.source) else { return Ok(Value::Null) };
    let types = &analysis.checked.program.types;
    let mut untyped = Untyped::default();
    walk::walk_module(&mut untyped, unit.ast);
    let mut hints: Vec<(u32, i64, String)> = Vec::new();
    for place in untyped.0 {
        let shown = declared_type(analysis, unit, place.start).map(|ty| types.display(ty));
        hints.extend(shown.filter(|ty| ty.len() <= LONGEST).map(|ty| (place.end, TYPE, format!(": {ty}"))));
    }
    for call in calls(analysis, unit) {
        let found = signatures(analysis, unit, &call);
        let Some(signature) = found.get(call.overload.unwrap_or(0)) else { continue };
        for (argument, parameter) in call.args.iter().zip(&signature.params) {
            // After a spread nobody knows which parameter each argument is of.
            if argument.spread.is_some() || parameter.rest {
                break;
            }
            if is_bare(&argument.expr) {
                let start = Place::of(0, argument.expr.as_ref()).start;
                hints.push((start, PARAMETER, format!("{}:", parameter.name)));
            }
        }
    }
    hints.retain(|(at, ..)| (range.0..=range.1).contains(at));
    hints.sort_unstable();
    let one = |(at, kind, label): (u32, i64, String)| {
        let side = if kind == PARAMETER { ("paddingRight", true.into()) } else { ("paddingLeft", false.into()) };
        object([("position", position(&index, at)), ("label", label.into()), ("kind", kind.into()), side])
    };
    Ok(Value::Array(hints.into_iter().map(one).collect()))
}
