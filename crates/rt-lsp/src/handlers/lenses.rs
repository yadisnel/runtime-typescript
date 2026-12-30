//! `textDocument/codeLens`: what runs a test or a route, above it.

use rt_json_core::Value;
use rt_lint::names::Kind;
use rtc_diag::source_map::LineIndex;
use rtc_resolve::entries::EntryKind;
use rtc_swc::ast::{CallExpr, Callee, Expr, Lit, ModuleDecl, ModuleItem};
use rtc_syntax::walk::{self, Visit};

use crate::handlers::UriOf;
use crate::language::Asked;
use crate::message::object;
use crate::names::{Place, Unit, Units};
use crate::outline::declarations;
use crate::overlay::range;
use crate::server::Refusal;

/// The command of the editor that runs one of rt.
const RUN: &str = "rt.run";
/// The module of the tests, and the function that declares one.
const TEST: (&str, &str) = ("rt:test", "test");
/// The names under which a route file exports what answers a method.
const METHODS: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];

/// The tests of a module: where each one is declared, and its name.
struct Tests<'a> {
    unit: &'a Unit<'a>,
    found: Vec<(Place, String)>,
}

impl<'a> Visit<'a> for Tests<'a> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr
            && let Some(name) = self.declared(call)
        {
            self.found.push((Place::of(self.unit.source, call), name));
        }
        walk::walk_expr(self, expr);
    }
}

impl Tests<'_> {
    /// The name of the test that a call declares; none when it is not a text the server knows.
    fn declared(&self, call: &CallExpr) -> Option<String> {
        let Callee::Expr(callee) = &call.callee else { return None };
        let Expr::Ident(ident) = callee.as_ref() else { return None };
        let is_test = matches!(self.unit.names.binding(ident)?.kind,
            Kind::Import { module, name: Some(name) } if (module, name) == TEST);
        let Expr::Lit(Lit::Str(name)) = call.args.first()?.expr.as_ref() else { return None };
        is_test.then(|| name.value.to_string_lossy().into_owned())
    }
}

/// The expression of `rt test --filter` that only one name fits.
fn filter(name: &str) -> String {
    let mut out = String::from("^");
    for c in name.chars() {
        if r"\^$.|?*+()[]{}/".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out + "$"
}

fn lens(index: &LineIndex<'_>, place: Place, title: String, arguments: &[&str]) -> Value {
    let arguments = arguments.iter().map(|argument| (*argument).into()).collect();
    let command = object([("title", title.into()), ("command", RUN.into()), ("arguments", Value::Array(arguments))]);
    object([("range", range(index, (place.start, place.end))), ("command", command)])
}

/// The routes of a file: the place of what answers each method, with the method.
fn answers(unit: &Unit<'_>, kind: EntryKind) -> Vec<(Place, String)> {
    if matches!(kind, EntryKind::Page | EntryKind::SiteFile | EntryKind::SocialImage) {
        let default = unit.ast.body.iter().find(|item| {
            let ModuleItem::ModuleDecl(decl) = item else { return false };
            matches!(decl, ModuleDecl::ExportDefaultDecl(_) | ModuleDecl::ExportDefaultExpr(_))
        });
        return default.map(|item| (Place::of(unit.source, item), METHODS[0].to_owned())).into_iter().collect();
    }
    let all = declarations(unit.source, unit.ast).into_iter();
    all.filter(|one| one.depth == 0 && METHODS.contains(&&*one.name)).map(|one| (one.place, one.name)).collect()
}

/// `textDocument/codeLens`.
///
/// # Errors
///
/// None; the type is that of the handlers.
pub fn answer(asked: Asked<'_>, _: &Value, _: UriOf<'_>) -> Result<Value, Refusal> {
    let Asked { project, source } = asked;
    let units = project.analysis.as_ref().map(Units::of);
    let Some(unit) = units.as_ref().and_then(|units| units.0.get(&source)) else {
        return Ok(Value::Array(Vec::new()));
    };
    let index = LineIndex::new(&project.sources[source].text);
    let path = project.sources[source].path.as_str();
    let entry = project.entries.iter().find(|entry| entry.path == path);
    let mut found = Vec::new();
    if entry.is_some_and(|entry| entry.kind == EntryKind::Test) {
        let mut tests = Tests { unit, found: Vec::new() };
        walk::walk_module(&mut tests, unit.ast);
        for (place, name) in tests.found {
            found.push(lens(&index, place, "Run the test".to_owned(), &["test", path, "--filter", &filter(&name)]));
        }
    }
    let is_served =
        |kind| matches!(kind, EntryKind::Page | EntryKind::Endpoint | EntryKind::SiteFile | EntryKind::SocialImage);
    if let Some(entry) = entry.filter(|entry| is_served(entry.kind)) {
        for (place, method) in answers(unit, entry.kind) {
            for pattern in &entry.patterns {
                found.push(lens(&index, place, format!("Run {method} {pattern}"), &["dev"]));
                found.push(lens(&index, place, format!("Debug {method} {pattern}"), &["dev", "--inspect"]));
            }
        }
    }
    Ok(Value::Array(found))
}

#[cfg(test)]
mod tests {
    use super::filter;

    #[test]
    fn a_filter_takes_the_name_as_it_is_written() {
        assert_eq!(filter("adds 1 + 1 (fast)"), r"^adds 1 \+ 1 \(fast\)$");
        assert_eq!(filter("GET /a.b"), r"^GET \/a\.b$");
    }
}
