//! Which of the values that a loop gives a variable are still in it when the next turn starts: `x = undefined; f(); x = 1`
//! leaves the second one.

use rtc_swc::ast::{AssignExpr, AssignOp, AssignTarget, Expr, SimpleAssignTarget, Stmt};
use rtc_swc::common::{Span, Spanned};

use crate::walk::{Visit, walk_expr, walk_stmt};

/// The values that a variable may hold at a point, by their places; nothing where no path gets.
type Held = Option<Vec<Span>>;

/// The assignments `name = value` in a piece of code, and whether a `continue` is there.
struct Inside<'a> {
    name: &'a str,
    values: Vec<Span>,
    goes_on: bool,
}

impl<'a> Visit<'a> for Inside<'_> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        self.goes_on |= matches!(stmt, Stmt::Continue(_));
        walk_stmt(self, stmt);
    }

    fn expr(&mut self, expr: &'a Expr) {
        // The body of a function runs elsewhere.
        if matches!(expr, Expr::Arrow(_) | Expr::Fn(_)) {
            return;
        }
        self.values.extend(given_to(self.name, expr).map(|assign| assign.right.span()));
        walk_expr(self, expr);
    }
}

/// The assignment `name = value` that `expr` is.
fn given_to<'a>(name: &str, expr: &'a Expr) -> Option<&'a AssignExpr> {
    let Expr::Assign(assign) = expr else { return None };
    let AssignTarget::Simple(SimpleAssignTarget::Ident(target)) = &assign.left else { return None };
    (assign.op == AssignOp::Assign && *target.id.sym == *name).then_some(assign)
}

fn joined(one: Held, other: Held) -> Held {
    match (one, other) {
        (Some(one), Some(other)) => Some([one, other].concat()),
        (one, other) => one.or(other),
    }
}

/// The body of a loop, for one variable.
struct Paths<'a> {
    name: &'a str,
    /// What it holds at each `continue`.
    turns: Held,
}

impl Paths<'_> {
    fn inside(&self, visit: impl FnOnce(&mut Inside<'_>)) -> (Vec<Span>, bool) {
        let mut inside = Inside { name: self.name, values: Vec::new(), goes_on: false };
        visit(&mut inside);
        (inside.values, inside.goes_on)
    }

    /// After `expr`, which gives the variable its value at once or on some of its paths.
    fn after_expr(&self, expr: &Expr, held: Held) -> Held {
        let held = held?;
        let values = self.inside(|inside| inside.expr(expr)).0;
        let is_sure = given_to(self.name, crate::flow::without_assertions(expr)).is_some();
        Some(if is_sure { values } else { [held, values].concat() })
    }

    fn after(&mut self, stmt: &Stmt, held: Held) -> Held {
        held.as_ref()?;
        match stmt {
            Stmt::Block(block) => block.stmts.iter().fold(held, |held, stmt| self.after(stmt, held)),
            Stmt::Expr(statement) => self.after_expr(&statement.expr, held),
            Stmt::If(branch) => {
                let held = self.after_expr(&branch.test, held);
                let other = branch.alt.as_ref().map_or_else(|| held.clone(), |alt| self.after(alt, held.clone()));
                joined(self.after(&branch.cons, held), other)
            }
            // A `break` here is of this loop: those of the statements inside are not looked at one by one.
            Stmt::Break(_) | Stmt::Return(_) | Stmt::Throw(_) => None,
            Stmt::Continue(_) => {
                self.turns = joined(self.turns.take(), held);
                None
            }
            // Any of its values may be there after it, or at one of its jumps.
            _ => {
                let (values, goes_on) = self.inside(|inside| inside.stmt(stmt));
                let held = held.map(|held| [held, values].concat());
                if goes_on {
                    self.turns = joined(self.turns.take(), held.clone());
                }
                held
            }
        }
    }
}

/// The places of the values given to `name` in `body`, or in the `update` of the loop, that the next turn may find.
pub(crate) fn kept_values(name: &str, body: &Stmt, update: Option<&Expr>) -> Vec<Span> {
    let mut paths = Paths { name, turns: None };
    let end = paths.after(body, Some(Vec::new()));
    let end = joined(paths.turns.take(), end);
    update.map_or(end.clone(), |update| paths.after_expr(update, end)).unwrap_or_default()
}
