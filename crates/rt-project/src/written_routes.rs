//! What is wrong with the calls of `route` and `router` of `rt:http` that is known when the program is checked:
//! `route::pattern` for a text that is no pattern, `route::duplicate` for two routes of one list with the same paths, and
//! `route::parameter` for a type of the parameters that the pattern does not give.

use rtc_analysis::templates::known_text;
use rtc_analysis::text_forms::{NoText, text_fields};
use rtc_diag::Code;
use rtc_resolve::patterns::{are_same, parameters, problem};
use rtc_swc::ast::{CallExpr, Callee, Expr};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::intern::{Interner, Type, TypeId};
use rtc_types::{Checked, wrong_parameter};

use crate::text_names::{Misfit, Names};

/// The folders of the module with the functions and of the one that exports them.
const MODULES: [&str; 2] = ["rt:http/", "rt:web/"];
const ROUTE: &str = "route";
const ROUTER: &str = "router";

/// What is wrong with the routes that the program writes, in its order.
pub(crate) fn misfits(checked: &Checked) -> Vec<Misfit> {
    let program = &checked.program;
    let (mut types, mut out) = (program.types.clone(), Vec::new());
    for module in program.modules.iter().filter(|module| !module.name.starts_with("rt:")) {
        let mut finder = Finder { names: Names { program, file: module.file }, types: &mut types, out: &mut out };
        walk_module(&mut finder, &module.ast);
    }
    out
}

struct Finder<'p, 'o> {
    names: Names<'p>,
    types: &'o mut Interner,
    out: &'o mut Vec<Misfit>,
}

impl<'a> Visit<'a> for Finder<'_, '_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            if is_call(self.names, call, ROUTE) {
                self.route(call);
            } else if is_call(self.names, call, ROUTER) {
                self.router(call);
            }
        }
        walk_expr(self, expr);
    }
}

/// Whether `call` is one of the function `name` of the library.
fn is_call(names: Names<'_>, call: &CallExpr, name: &str) -> bool {
    let Callee::Expr(callee) = &call.callee else { return false };
    let Some(symbol) = names.named(callee) else { return false };
    let symbol = &names.program.symbols[symbol];
    let module = names.program.module(symbol.file);
    symbol.name == name && module.is_some_and(|module| MODULES.iter().any(|folder| module.name.starts_with(folder)))
}

/// The first argument of `call`, unless what goes there is not written.
fn first(call: &CallExpr) -> Option<&Expr> {
    call.args.first().filter(|argument| argument.spread.is_none()).map(|argument| &*argument.expr)
}

impl Finder<'_, '_> {
    fn known(&self, expr: &Expr) -> Option<String> {
        known_text(self.names.program, self.names.file, expr)
    }

    fn report(&mut self, code: Code, at: &impl Spanned, message: String) {
        self.out.push(Misfit { message, ..Misfit::at(code, self.names.file, at.span()) });
    }

    fn route(&mut self, call: &CallExpr) {
        let Some(written) = first(call) else { return };
        let Some(pattern) = self.known(written) else { return };
        if let Some(problem) = problem(&pattern) {
            let message = format!("`{pattern}` is not the pattern of a route: {problem}");
            return self.report(Code::RoutePattern, written, message);
        }
        let given = self.names.program.type_arguments_at(self.names.file, call.span);
        let Some(ty) = given.and_then(|given| given.arguments.first().copied()) else { return };
        if let Some(at) = call.type_args.as_deref()
            && let Some(message) = self.wrong_type(ty, &parameters(&pattern))
        {
            self.report(Code::RouteParameter, at, message);
        }
    }

    /// What is wrong with `ty`, the type that the program gives to the parameters `names` of a pattern.
    fn wrong_type(&mut self, ty: TypeId, names: &[String]) -> Option<String> {
        let ty = self.types.expand(ty);
        if !matches!(self.types.get(ty), Type::Object { .. }) {
            return None;
        }
        match text_fields(self.names.program, self.types, ty) {
            Ok(fields) => fields.iter().find_map(|field| wrong_parameter(&field.name, field.is_list, false, &[names])),
            Err(NoText { name, ty }) => {
                Some(format!("`{name}` of the path is a `{}`, which no text gives", self.types.display(ty)))
            }
        }
    }

    /// Reports the routes of the list of `call` that have the paths of one before.
    fn router(&mut self, call: &CallExpr) {
        let Some(Expr::Array(list)) = first(call) else { return };
        let mut patterns: Vec<String> = Vec::new();
        for element in list.elems.iter().flatten().filter(|element| element.spread.is_none()) {
            let Expr::Call(route) = &*element.expr else { continue };
            let Some(written) = first(route).filter(|_| is_call(self.names, route, ROUTE)) else { continue };
            let Some(pattern) = self.known(written) else { continue };
            if let Some(same) = patterns.iter().find(|same| are_same(same, &pattern)) {
                let message = format!("`{same}` and `{pattern}` are the same route");
                self.report(Code::RouteDuplicate, written, message);
            }
            patterns.push(pattern);
        }
    }
}
