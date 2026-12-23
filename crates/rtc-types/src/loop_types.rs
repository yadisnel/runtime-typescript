//! What a variable a loop assigns may hold at the start of any of its turns. The loop is not run to a fixed point: each
//! value it assigns is typed with the variable at its widest, its declared type, which covers every turn.

use rtc_swc::ast::{AssignOp, AssignTarget, Callee, Expr, ForHead, MemberProp, Pat, SimpleAssignTarget, Stmt};

use crate::binder::Checker;
use crate::flow::Fact;
use crate::intern::{TypeId, well_known};
use crate::walk::{Visit, walk_expr, walk_pat, walk_stmt};

/// A variable a loop assigns, with its name and the type it has before the loop.
pub(crate) type Entered = (usize, String, TypeId);

/// The values a loop gives one variable, and the names its body declares.
struct Values<'a> {
    name: &'a str,
    given: Vec<&'a Expr>,
    declared: Vec<String>,
    /// Whether it is written in another way: `x++`, `x += 1`, a pattern.
    is_unknown: bool,
}

impl<'a> Visit<'a> for Values<'a> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        let head = match stmt {
            Stmt::ForOf(looping) => Some(&looping.left),
            Stmt::ForIn(looping) => Some(&looping.left),
            _ => None,
        };
        if let Some(ForHead::Pat(pat)) = head {
            self.is_unknown |= names_of(pat).iter().any(|name| name == self.name);
        }
        walk_stmt(self, stmt);
    }

    fn pat(&mut self, pat: &'a Pat) {
        self.declared.extend(names_of(pat));
        walk_pat(self, pat);
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            // The body of a function runs elsewhere.
            Expr::Arrow(_) | Expr::Fn(_) => return,
            Expr::Update(update) => {
                self.is_unknown |= matches!(&*update.arg, Expr::Ident(ident) if *ident.sym == *self.name);
            }
            Expr::Assign(assign) => match &assign.left {
                AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) if *binding.id.sym == *self.name => {
                    if assign.op == AssignOp::Assign && is_plain(&assign.right) {
                        self.given.push(&assign.right);
                    } else {
                        self.is_unknown = true;
                    }
                }
                AssignTarget::Simple(SimpleAssignTarget::Ident(_) | SimpleAssignTarget::Member(_)) => {}
                _ => self.is_unknown = true,
            },
            _ => {}
        }
        walk_expr(self, expr);
    }
}

fn names_of(pat: &Pat) -> Vec<String> {
    let mut names = Vec::new();
    crate::patterns::pattern_names(pat, &mut names);
    names.into_iter().map(|(name, _)| name).collect()
}

/// Whether the type of `expr` can be asked for apart from the statements around it: it neither assigns nor holds a
/// function, a class or a literal with parts.
fn is_plain(expr: &Expr) -> bool {
    match expr {
        Expr::Ident(_) | Expr::Lit(_) | Expr::This(_) => true,
        Expr::Paren(paren) => is_plain(&paren.expr),
        Expr::Unary(unary) => is_plain(&unary.arg),
        Expr::Bin(binary) => is_plain(&binary.left) && is_plain(&binary.right),
        Expr::Cond(cond) => [&cond.test, &cond.cons, &cond.alt].into_iter().all(|part| is_plain(part)),
        Expr::Tpl(template) => template.exprs.iter().all(|part| is_plain(part)),
        Expr::Member(member) => {
            let is_steady = match &member.prop {
                MemberProp::Computed(computed) => is_plain(&computed.expr),
                _ => true,
            };
            is_steady && is_plain(&member.obj)
        }
        Expr::Call(call) => {
            let is_steady = matches!(&call.callee, Callee::Expr(callee) if is_plain(callee));
            is_steady && call.args.iter().all(|arg| arg.spread.is_none() && is_plain(&arg.expr))
        }
        _ => false,
    }
}

impl Checker {
    /// The type of each of `entered` at the start of any turn of the loop whose `body` assigns it: the one it has before
    /// the loop and those of the values assigned. A variable whose values cannot be typed apart keeps its declared type,
    /// the one it has while this is asked.
    pub(crate) fn loop_facts(&mut self, entered: &[Entered], body: &Stmt) -> Vec<Fact> {
        let mut facts = Vec::new();
        for (index, name, before) in entered {
            let is_unknown = self.symbols[*index].ty == well_known::ERROR;
            let mut values = Values { name, given: Vec::new(), declared: Vec::new(), is_unknown };
            values.stmt(body);
            let own = |read: &String| values.declared.contains(read);
            let reads_own =
                || values.given.iter().any(|given| crate::default_cycles::read_for_type(given).iter().any(own));
            if values.is_unknown || values.given.is_empty() || own(name) || reads_own() {
                continue;
            }
            if let Some(ty) = self.joined_values(*index, *before, &values.given) {
                facts.push((*index, ty));
            }
        }
        facts
    }

    /// `before` with what assigning each of `given` leaves in the variable `index`; nothing when one has no known type.
    fn joined_values(&mut self, index: usize, before: TypeId, given: &[&Expr]) -> Option<TypeId> {
        let declared = self.symbols[index].ty;
        let mut held = vec![before];
        for value in given {
            // Its errors are reported where the loop is checked.
            let reported = self.diagnostics.len();
            let ty = self.check_expr(value, Some(declared));
            self.diagnostics.drain(reported..);
            if ty == well_known::ERROR {
                return None;
            }
            held.push(self.held_after(index, ty));
        }
        Some(self.types.union(&held))
    }
}
