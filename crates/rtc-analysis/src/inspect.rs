//! Which type parameters a generic function looks into: one that is only moved, stored, passed on or
//! returned needs the same code for every type held the same way, so its instantiations over pointers can be merged.
//! Any use not known to move the value counts as a look.

use std::collections::BTreeSet;

use rtc_swc::ast::{
    AssignOp, AssignTarget, BinaryOp, Callee, Expr, ForOfStmt, MemberExpr, OptChainBase, Pat, Stmt, UnaryOp,
};
use rtc_types::intern::{Type, TypeId};
use rtc_types::walk::{Visit, walk_expr, walk_pat, walk_stmt};

use crate::model::{Body, FunctionId, Model, Named, Param, callee_member, member_name};
use crate::mono::scope;

/// The members of an array that move its elements without looking into them.
const MOVING_MEMBERS: [&str; 20] = [
    "at",
    "concat",
    "every",
    "fill",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "forEach",
    "length",
    "map",
    "pop",
    "push",
    "reverse",
    "shift",
    "slice",
    "some",
    "splice",
    "unshift",
    "with",
];

/// The names of the type parameters whose values function `id` looks into, nested functions left out.
#[must_use]
pub fn inspected(model: &Model<'_>, id: FunctionId) -> BTreeSet<String> {
    let info = &model.functions[id];
    let mut looks = Looks { model, file: info.node.file, function: id, found: BTreeSet::new() };
    for param in &info.params {
        if let Param::Pattern(pattern) = param {
            looks.pat(pattern);
        }
    }
    match info.body {
        Body::Block(stmts) => stmts.iter().for_each(|s| looks.stmt(s)),
        Body::Expr(expr) => looks.expr(expr),
        Body::Class(class) => {
            class.body.iter().filter_map(crate::collect::instance_initializer).for_each(|e| looks.expr(e));
            for member in &class.body {
                if let rtc_swc::ast::ClassMember::Constructor(constructor) = member {
                    constructor.body.iter().flat_map(|b| &b.stmts).for_each(|s| looks.stmt(s));
                }
            }
        }
        Body::Module(_) => {}
    }
    looks.found
}

struct Looks<'m, 'p> {
    model: &'m Model<'p>,
    file: usize,
    function: FunctionId,
    found: BTreeSet<String>,
}

impl Looks<'_, '_> {
    /// `expr` is looked into: so are the type parameters its value may be of.
    fn look(&mut self, expr: &Expr) {
        if let Some(ty) = self.model.program.type_of(self.file, expr) {
            self.look_type(ty);
        }
    }

    fn look_type(&mut self, ty: TypeId) {
        let types = &self.model.program.types;
        for member in types.members(ty) {
            if matches!(types.get(member), Type::Param(_) | Type::Utility { .. }) {
                self.found.insert(types.display(member));
            }
        }
    }

    fn look_inside(&mut self, expr: &Expr) {
        if let Some(ty) = self.model.program.type_of(self.file, expr) {
            let inside = crate::subst::parameters(&self.model.program.types, ty);
            self.found.extend(inside.into_iter().map(|(_, name)| name));
        }
    }

    /// The object of a member access. A field is read without looking into it; a method or an accessor of the
    /// program is code of its own, chosen by the type of the object.
    /// Notes a pattern that takes a value apart. No type is known for it, so it may be of any of the parameters.
    fn look_apart(&mut self) {
        self.found.extend(scope(self.model, self.function));
    }

    fn member(&mut self, member: &MemberExpr) {
        self.look(&member.obj);
        let methods = self.model.classes.iter().flatten().flat_map(|c| &c.methods);
        if let Some(name) = member_name(&member.prop)
            && methods.into_iter().any(|m| m.name == name)
        {
            self.look_inside(&member.obj);
        }
    }

    /// The arguments of a call of native code, which may print or compare them, and the object it is a member of.
    fn call(&mut self, callee: &Expr, arguments: &[rtc_swc::ast::ExprOrSpread]) {
        let native = if let Some(member) = callee_member(callee) {
            let moves = member_name(&member.prop).is_some_and(|n| MOVING_MEMBERS.contains(&n.as_str()));
            if !moves {
                self.look_inside(&member.obj);
            }
            !moves
        } else {
            matches!(self.model.named(self.file, callee), Some(Named::Native(_)))
        };
        for argument in arguments {
            if native || argument.spread.is_some() {
                self.look(&argument.expr);
            }
        }
    }
}

impl<'a> Visit<'a> for Looks<'_, '_> {
    fn pat(&mut self, pat: &'a Pat) {
        if matches!(pat, Pat::Object(_) | Pat::Array(_)) {
            self.look_apart();
        }
        walk_pat(self, pat);
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::If(s) => self.look(&s.test),
            Stmt::While(s) => self.look(&s.test),
            Stmt::DoWhile(s) => self.look(&s.test),
            Stmt::Switch(s) => self.look(&s.discriminant),
            Stmt::ForOf(ForOfStmt { right, .. }) => self.look(right),
            Stmt::For(s) => s.test.iter().for_each(|e| self.look(e)),
            _ => {}
        }
        walk_stmt(self, stmt);
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            // A nested function is a function of its own, instantiated with this one.
            Expr::Arrow(_) | Expr::Fn(_) | Expr::Class(_) => return,
            Expr::Bin(e) if e.op == BinaryOp::NullishCoalescing => {}
            Expr::Bin(e) => [&e.left, &e.right].into_iter().for_each(|e| self.look(e)),
            Expr::Unary(e) if e.op == UnaryOp::Void => {}
            Expr::Unary(e) => self.look(&e.arg),
            Expr::Cond(e) => self.look(&e.test),
            Expr::Tpl(e) => e.exprs.iter().for_each(|e| self.look(e)),
            Expr::TsAs(e) => self.look(&e.expr),
            Expr::Await(e) => self.look(&e.arg),
            Expr::Yield(e) if e.delegate => e.arg.iter().for_each(|e| self.look(e)),
            Expr::Assign(e) if matches!(e.left, AssignTarget::Pat(_)) => self.look_apart(),
            Expr::Assign(e) if !matches!(e.op, AssignOp::Assign | AssignOp::NullishAssign) => self.look(&e.right),
            Expr::Array(e) => e.elems.iter().flatten().filter(|e| e.spread.is_some()).for_each(|e| self.look(&e.expr)),
            Expr::Object(e) => {
                for prop in &e.props {
                    if let rtc_swc::ast::PropOrSpread::Spread(spread) = prop {
                        self.look(&spread.expr);
                    }
                }
            }
            Expr::Member(e) => self.member(e),
            Expr::Call(e) => {
                if let Callee::Expr(callee) = &e.callee {
                    self.look(callee);
                    self.call(callee, &e.args);
                }
            }
            Expr::New(e) => self.call(&e.callee, e.args.as_deref().unwrap_or_default()),
            Expr::OptChain(e) => match e.base.as_ref() {
                OptChainBase::Member(member) => self.member(member),
                OptChainBase::Call(call) => self.call(&call.callee, &call.args),
            },
            Expr::TaggedTpl(e) => e.tpl.exprs.iter().for_each(|e| self.look(e)),
            Expr::JSXElement(_) | Expr::JSXFragment(_) => {
                // Every value interpolated in JSX is printed.
                struct Inside<'x, 'm, 'p>(&'x mut Looks<'m, 'p>);
                impl<'a> Visit<'a> for Inside<'_, '_, '_> {
                    fn expr(&mut self, expr: &'a Expr) {
                        self.0.look(expr);
                        walk_expr(self, expr);
                    }
                }
                walk_expr(&mut Inside(self), expr);
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}
