//! `lint::floating-promise` and `lint::await-in-loop`.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{Callee, Expr, Function, Ident, Stmt, UnaryOp};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{self, Visit};

use crate::module::{Module, bare, bounds, first_word, offset};
use crate::names::member_name;
use crate::nodes::Dropped;

/// A promise that nobody waits for.
pub fn floating(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for dropped in &module.nodes.dropped {
        let value = match bare(dropped.expr) {
            // An assignment keeps the promise.
            Expr::Assign(_) | Expr::Await(_) => continue,
            Expr::Unary(unary) if unary.op == UnaryOp::Void => &unary.arg,
            _ => dropped.expr,
        };
        if module.is_promise(value) && !is_handled(value) {
            let message = "nobody waits for this promise";
            let found = module.finding(Code::LintFloatingPromise, message, value.span(), "its errors are lost");
            out.push(if dropped.awaits { awaited(module, found, dropped, value) } else { found });
        }
    }
}

/// Whether a function of the program takes the error of the promise: the one of `catch`, or the second of `then`.
fn is_handled(promise: &Expr) -> bool {
    let Expr::Call(call) = bare(promise) else { return false };
    let Callee::Expr(callee) = &call.callee else { return false };
    let Expr::Member(member) = bare(callee) else { return false };
    match member_name(&member.prop) {
        Some("catch") => !call.args.is_empty(),
        Some("then") => call.args.len() > 1,
        Some("finally") => is_handled(&member.obj),
        _ => false,
    }
}

fn awaited(module: &Module<'_>, found: Diagnostic, dropped: &Dropped<'_>, value: &Expr) -> Diagnostic {
    let ((start, _), (from, to)) = (bounds(dropped.expr), bounds(value));
    let binds = matches!(value, Expr::Bin(_) | Expr::Cond(_) | Expr::Seq(_) | Expr::Arrow(_) | Expr::Yield(_));
    if binds {
        found.edit(module.span(start, from), "await (").edit(module.span(to, to), ")")
    } else {
        found.edit(module.span(start, from), "await ")
    }
}

/// An `await` in a loop whose turns do not need each other.
pub fn in_loops(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for looping in &module.nodes.loops {
        let body = match looping {
            Stmt::ForOf(looping) if !looping.is_await => &looping.body,
            Stmt::For(looping) if looping.update.is_some() => &looping.body,
            _ => continue,
        };
        let mut turn = Turn::default();
        turn.stmt(body);
        if turn.leaves || changes_outside(module, looping.span()) {
            continue;
        }
        if let Some(first) = turn.awaits.first() {
            let word = first_word(*first, "await");
            let message = "each turn of the loop waits for the one before";
            let found = module.finding(Code::LintAwaitInLoop, message, word, "one after another");
            out.push(found);
        }
    }
}

/// Whether a loop writes a name declared outside it.
fn changes_outside(module: &Module<'_>, looping: Span) -> bool {
    let (from, to) = (offset(looping.lo), offset(looping.hi));
    let inside = |at: u32| (from..to).contains(&at);
    let names = &module.names;
    names.writes.iter().any(|(at, binding)| inside(at - 1) && !inside(offset(names.bindings[*binding].span.lo)))
}

/// What the body of a loop does, without the functions inside it. The loops inside it have their own awaits, and may
/// leave this one too.
#[derive(Default)]
struct Turn<'a> {
    awaits: Vec<Span>,
    leaves: bool,
    /// How many loops of the body the walk is in.
    loops: usize,
    /// How many of its loops and of its `switch`, which a `break` without a label ends.
    ends: usize,
    /// The labels of the body that the walk is in.
    labels: Vec<&'a str>,
}

impl Turn<'_> {
    /// Whether a label is of a statement outside the body.
    fn is_outside(&self, label: &Ident) -> bool {
        !self.labels.contains(&&*label.sym)
    }
}

impl<'a> Visit<'a> for Turn<'a> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Return(_) => self.leaves = true,
            Stmt::Break(end) => {
                self.leaves |= end.label.as_ref().map_or(self.ends == 0, |label| self.is_outside(label));
            }
            // It may be the label of a loop around this one.
            Stmt::Continue(next) => self.leaves |= next.label.as_ref().is_some_and(|label| self.is_outside(label)),
            Stmt::Labeled(labeled) => {
                self.labels.push(&labeled.label.sym);
                walk::walk_stmt(self, stmt);
                self.labels.pop();
            }
            Stmt::For(_) | Stmt::ForOf(_) | Stmt::ForIn(_) | Stmt::While(_) | Stmt::DoWhile(_) => {
                (self.loops, self.ends) = (self.loops + 1, self.ends + 1);
                walk::walk_stmt(self, stmt);
                (self.loops, self.ends) = (self.loops - 1, self.ends - 1);
            }
            Stmt::Switch(_) => {
                self.ends += 1;
                walk::walk_stmt(self, stmt);
                self.ends -= 1;
            }
            _ => walk::walk_stmt(self, stmt),
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Arrow(_) | Expr::Class(_) => return,
            Expr::Yield(_) => self.leaves = true,
            Expr::Await(wait) if self.loops == 0 => self.awaits.push(wait.span),
            _ => {}
        }
        walk::walk_expr(self, expr);
    }

    fn function(&mut self, _function: &'a Function) {}
}
