//! What a variable a loop assigns may hold at the start of any of its turns. The loop is not run to a fixed point: each
//! value it assigns is typed with the variable at its widest, its declared type, which covers every turn.

use rtc_swc::ast::{AssignOp, AssignTarget, Callee, Expr, ForHead, MemberProp, Pat, SimpleAssignTarget, Stmt};
use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::flow::Fact;
use crate::intern::{TypeId, well_known};
use crate::kept_values::kept_values;
use crate::walk::{Visit, walk_expr, walk_pat, walk_stmt};

/// A variable a loop assigns, with its name and the type it has before the loop.
pub(crate) type Entered = (usize, String, TypeId);

/// The most times the test of a loop is asked for what it leaves in a variable that it assigns.
const MAX_ROUNDS: usize = 8;

/// What runs in each turn of a loop.
pub(crate) struct Turn<'a> {
    pub body: &'a Stmt,
    pub test: Option<&'a Expr>,
    pub update: Option<&'a Expr>,
    /// Whether the body runs before the test, as in a `do…while`.
    pub is_body_first: bool,
    /// Gives its value to what the head of a `for…of` or of a `for…in` names.
    pub bind: &'a dyn Fn(&mut Checker),
}

impl<'a> Turn<'a> {
    /// A turn with a body alone.
    pub(crate) fn of(body: &'a Stmt) -> Self {
        Self { body, test: None, update: None, is_body_first: false, bind: &|_| {} }
    }
}

/// The values a loop gives one variable, and the names its body declares.
struct Values<'a> {
    name: &'a str,
    given: Vec<Given<'a>>,
    declared: Vec<String>,
    /// Whether it is written in another way, as with a pattern.
    is_unknown: bool,
}

/// What a loop gives a variable.
#[derive(Clone, Copy)]
enum Given<'a> {
    /// `x = value`.
    Value(&'a Expr),
    /// `x++`, or `x += value` and the other operations.
    Computed(Option<&'a Expr>),
}

impl<'a> Given<'a> {
    fn value(self) -> Option<&'a Expr> {
        match self {
            Self::Value(value) => Some(value),
            Self::Computed(value) => value,
        }
    }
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
                if matches!(crate::flow::without_assertions(&update.arg), Expr::Ident(ident) if *ident.sym == *self.name)
                {
                    self.given.push(Given::Computed(None));
                }
            }
            Expr::Assign(assign) => match &assign.left {
                AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) if *binding.id.sym == *self.name => {
                    match assign.op {
                        _ if !is_plain(&assign.right) => self.is_unknown = true,
                        AssignOp::Assign => self.given.push(Given::Value(&assign.right)),
                        AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullishAssign => self.is_unknown = true,
                        _ => self.given.push(Given::Computed(Some(&assign.right))),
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
        Expr::Await(awaited) => is_plain(&awaited.arg),
        Expr::TsNonNull(present) => is_plain(&present.expr),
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

/// How many facts of each kind the check has at a point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reported {
    errors: usize,
    /// The reads of a variable that may be an error when the check ends.
    reads: usize,
    /// The points where the innermost `try` may stop.
    midway: usize,
}

impl Checker {
    /// The type of each of `entered` at the start of any `turn` of the loop that assigns it: the one it has before the
    /// loop and those of the values assigned. A variable whose values cannot be typed apart keeps its declared type, the
    /// one it has while this is asked.
    pub(crate) fn loop_facts(&mut self, entered: &[Entered], turn: &Turn<'_>) -> Vec<Fact> {
        let mut in_test = Vec::new();
        turn.test.iter().for_each(|test| crate::flow::assigned_in_expr(test, &mut in_test));
        let mut facts = Vec::new();
        for (index, name, before) in entered {
            let is_tested = in_test.contains(name);
            let known = self.given_by_turn((*index, name, *before), turn, is_tested);
            let ty = match turn.test {
                Some(test) if turn.is_body_first => {
                    let given = known.or_else(|| self.narrowed(*index));
                    given.map(|given| self.held_where_true(*index, given, test))
                }
                Some(test) if is_tested => known.and_then(|given| self.repeated(*index, given, test)),
                _ => known,
            };
            if let Some(ty) = ty {
                facts.push((*index, self.types.union(&[*before, ty])));
            }
        }
        facts
    }

    /// `before` with the type of each value that the body and the update of `turn` assign to the variable `index`, whose
    /// name is `name`. Nothing when they cannot be typed apart, or when none is seen and the test, as `is_tested` says,
    /// does not assign it either.
    fn given_by_turn(
        &mut self,
        (index, name, before): (usize, &str, TypeId),
        turn: &Turn<'_>,
        is_tested: bool,
    ) -> Option<TypeId> {
        let is_unknown = self.symbols[index].ty == well_known::ERROR;
        let mut values = Values { name, given: Vec::new(), declared: Vec::new(), is_unknown };
        values.stmt(turn.body);
        // What the body declares is not seen from the update.
        let is_shadowed = values.declared.iter().any(|declared| declared == name);
        turn.update.iter().for_each(|update| values.expr(update));
        let own = |read: &String| values.declared.contains(read);
        let mut read = values.given.iter().filter_map(|given| given.value());
        let reads_own = read.any(|value| crate::default_cycles::read_for_type(value).iter().any(own));
        if values.is_unknown || is_shadowed || reads_own || (values.given.is_empty() && !is_tested) {
            return None;
        }
        // One that another takes the place of in the same turn is never seen at its start.
        let kept = kept_values(name, turn.body, turn.update);
        values.given.retain(|given| match given {
            Given::Value(value) => kept.contains(&value.span()),
            Given::Computed(_) => true,
        });
        self.joined_values(index, before, &values.given)
    }

    /// The type of the variable `index`, which `test` assigns, at the start of any turn: `given`, and what `test` leaves
    /// in it when it is true, which may depend on what the variable had.
    fn repeated(&mut self, index: usize, given: TypeId, test: &Expr) -> Option<TypeId> {
        let mut held = given;
        for _ in 0..MAX_ROUNDS {
            let left = self.held_where_true(index, held, test);
            let next = self.types.union(&[held, left]);
            if next == held {
                return Some(held);
            }
            held = next;
        }
        None
    }

    /// `before` with what assigning each of `given` leaves in the variable `index`; nothing when one has no known type.
    fn joined_values(&mut self, index: usize, before: TypeId, given: &[Given<'_>]) -> Option<TypeId> {
        let declared = self.symbols[index].ty;
        let mut held = vec![before];
        for given in given {
            let ty = match given {
                Given::Value(value) => self.type_apart(value, Some(declared)),
                Given::Computed(value) => self.computed(before, *value)?,
            };
            if ty == well_known::ERROR {
                return None;
            }
            held.push(self.held_after(index, ty));
        }
        Some(self.types.union(&held))
    }

    /// How much a pass that only wants a type may add.
    pub(crate) fn reported(&self) -> Reported {
        Reported {
            errors: self.diagnostics.len(),
            reads: self.declared.deferred_reads.len(),
            midway: self.midway_noted(),
        }
    }

    /// Goes back to what there was at `reported`, after a pass that only wanted a type.
    pub(crate) fn forget_since(&mut self, reported: Reported) {
        self.diagnostics.truncate(reported.errors);
        self.declared.deferred_reads.truncate(reported.reads);
        self.forget_midway(reported.midway);
    }

    /// The type of `value`, whose errors are reported where the loop is checked.
    fn type_apart(&mut self, value: &Expr, expected: Option<TypeId>) -> TypeId {
        let reported = self.reported();
        let ty = self.check_expr(value, expected);
        self.forget_since(reported);
        ty
    }

    /// What an operation with `value`, or `x++`, leaves in a variable that holds a `before`: another number, `bigint` or
    /// string when both are that. Nothing in the other cases.
    fn computed(&mut self, before: TypeId, value: Option<&Expr>) -> Option<TypeId> {
        let value = value.map(|value| self.type_apart(value, None));
        [well_known::NUMBER, well_known::BIGINT, well_known::STRING].into_iter().find(|kind| {
            let mut is_kind = |ty| self.types.widen(ty) == *kind;
            is_kind(before) && value.is_none_or(is_kind)
        })
    }
}
