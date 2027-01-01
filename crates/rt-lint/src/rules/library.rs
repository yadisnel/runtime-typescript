//! The rules about calls of the standard library: `lint::unsafe-html`, `lint::csrf-off`, `lint::static-nonce` and
//! `lint::metric-cardinality`.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{BinaryOp, CallExpr, Callee, Expr, Lit, Prop, PropOrSpread};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{self, Visit};

use crate::module::{Module, bare};
use crate::names::member_name;

/// The place of the options of `aead.encrypt`.
const ENCRYPT_OPTIONS: usize = 3;
/// The types that hold what a request brings.
const REQUEST: [&str; 5] = ["Ctx", "Request", "URL", "Headers", "Cookies"];
/// What makes a metric in `rt:metrics`, and the type it gives.
const METRICS: [(&str, &str); 3] = [("counter", "Counter"), ("gauge", "Gauge"), ("histogram", "Histogram")];

/// The calls of the module, with what each one calls.
pub fn calls<'m>(module: &'m Module<'_>) -> impl Iterator<Item = (&'m CallExpr, &'m Expr)> {
    module.nodes.exprs.iter().filter_map(|expr| match expr {
        Expr::Call(call) => match &call.callee {
            Callee::Expr(callee) => Some((call, callee.as_ref())),
            _ => None,
        },
        _ => None,
    })
}

/// `unsafeHTML` with a text that is not constant.
pub fn unsafe_html(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for (call, callee) in calls(module) {
        let Some(text) = call.args.first() else { continue };
        if module.is_from(callee, "rt:ui", "unsafeHTML") && !module.is_constant(&text.expr) {
            let message = "`unsafeHTML` puts in the page a text that is not constant";
            out.push(module.finding(Code::LintUnsafeHtml, message, text.expr.span(), "nothing escapes it"));
        }
    }
}

/// An action without its token.
pub fn csrf_off(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for (call, callee) in calls(module) {
        if !module.is_from(callee, "rt:http", "action") {
            continue;
        }
        let option = call.args.get(1).and_then(|options| module.field(&options.expr, "csrf"));
        if let (Some(value), Some(options)) = (option, call.args.get(1))
            && matches!(module.held(value), Expr::Lit(Lit::Bool(token)) if !token.value)
        {
            let message = "the action does not ask for its CSRF token";
            out.push(module.finding(Code::LintCsrfOff, message, options.expr.span(), "`csrf` is off"));
        }
    }
}

/// An encryption with a constant nonce.
pub fn static_nonce(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for (call, callee) in calls(module) {
        if !module.is_from(callee, "rt:crypto", "aead.encrypt") {
            continue;
        }
        let nonce = call.args.get(ENCRYPT_OPTIONS).and_then(|options| module.field(&options.expr, "nonce"));
        if let (Some(nonce), Some(options)) = (nonce, call.args.get(ENCRYPT_OPTIONS))
            && module.is_constant(nonce)
        {
            let message = "every message is encrypted with the same nonce";
            out.push(module.finding(Code::LintStaticNonce, message, options.expr.span(), "a constant nonce"));
        }
    }
}

/// A label with data of the request.
pub fn metric_cardinality(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for (call, callee) in calls(module) {
        let Expr::Member(member) = bare(callee) else { continue };
        let records = member_name(&member.prop).is_some_and(|name| matches!(name, "inc" | "set" | "observe" | "time"));
        let Some(Expr::Object(labels)) = call.args.get(1).map(|labels| module.held(&labels.expr)) else { continue };
        if !records || !is_metric(module, &member.obj) {
            continue;
        }
        for label in &labels.props {
            let PropOrSpread::Prop(label) = label else { continue };
            let from_request = match label.as_ref() {
                Prop::KeyValue(pair) => brings_request(module, &pair.value),
                Prop::Shorthand(name) => brings_request(module, &Expr::Ident(name.clone())),
                _ => false,
            };
            if from_request {
                let message = "a label of the metric takes its value from the request";
                out.push(module.finding(Code::LintMetricCardinality, message, label.span(), "one series per value"));
            }
        }
    }
}

fn is_metric(module: &Module<'_>, object: &Expr) -> bool {
    let ty = module.type_name(object);
    let makes = |maker: &Expr| {
        let Expr::Call(call) = maker else { return false };
        let Callee::Expr(callee) = &call.callee else { return false };
        module.imported(callee).is_some_and(|(from, name)| {
            let name = name.rsplit('.').next().unwrap_or_default();
            from == "rt:metrics" && METRICS.iter().any(|(maker, _)| *maker == name)
        })
    };
    METRICS.iter().any(|(_, name)| *name == ty) || makes(module.held(object))
}

/// Whether the value of an expression has a piece of the request in it.
fn brings_request(module: &Module<'_>, expr: &Expr) -> bool {
    let mut search = Search { module, found: false };
    search.expr(expr);
    search.found
}

const fn is_comparison(op: BinaryOp) -> bool {
    use BinaryOp::{EqEq, EqEqEq, Gt, GtEq, In, InstanceOf, Lt, LtEq, NotEq, NotEqEq};
    matches!(op, EqEq | EqEqEq | Gt | GtEq | In | InstanceOf | Lt | LtEq | NotEq | NotEqEq)
}

struct Search<'m, 'a> {
    module: &'m Module<'a>,
    found: bool,
}

impl<'e> Visit<'e> for Search<'_, '_> {
    fn expr(&mut self, expr: &'e Expr) {
        match expr {
            Expr::Ident(_) => {
                let held = self.module.held(expr);
                if !matches!(held, Expr::Ident(_)) && !self.found {
                    self.found = brings_request(self.module, held);
                }
            }
            // A comparison gives one of two values, and the method is one of a few.
            Expr::Bin(binary) if is_comparison(binary.op) => {}
            Expr::Cond(cond) => {
                self.expr(&cond.cons);
                self.expr(&cond.alt);
            }
            Expr::Member(member) => {
                let ty = self.module.type_name(&member.obj);
                let ty = ty.split('<').next().unwrap_or_default();
                if member_name(&member.prop) == Some("method") {
                    return;
                }
                if REQUEST.contains(&ty) {
                    self.found = true;
                }
                walk::walk_expr(self, expr);
            }
            _ => walk::walk_expr(self, expr),
        }
    }
}
