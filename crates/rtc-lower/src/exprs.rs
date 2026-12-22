//! Expressions (009 FR-010): literals, names, assignments, calls, and the ones that choose what they evaluate.

use rtc_ir::text::Wtf8;
use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::ast::{
    AssignExpr, AssignOp, AssignTarget, BinExpr, BinaryOp, CallExpr, Callee, CondExpr, Expr, Ident, Lit,
    SimpleAssignTarget, UnaryOp, UpdateExpr, UpdateOp,
};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::well_known;

use crate::context::{FunctionCx, Lower};
use crate::functions::Source;
use crate::types::is_unit;

/// `expr` without the parentheses around it.
pub(crate) fn bare(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(paren) => bare(&paren.expr),
        expr => expr,
    }
}

impl FunctionCx<'_, '_> {
    /// The value of `expr`.
    pub fn expr(&mut self, expr: &Expr) -> Lower<Value> {
        self.at(expr.span(), |f| f.expr_here(expr))
    }

    /// The value of `expr` as a `ty`.
    pub fn expr_as(&mut self, expr: &Expr, ty: &Type) -> Lower<Value> {
        let value = self.expr(expr)?;
        self.convert(value, ty, expr.span())
    }

    fn expr_here(&mut self, expr: &Expr) -> Lower<Value> {
        match expr {
            Expr::Paren(paren) => self.expr(&paren.expr),
            Expr::Lit(lit) => self.literal(lit),
            Expr::Ident(ident) => self.name(expr, ident),
            Expr::Unary(unary) if unary.op == UnaryOp::Void => {
                self.expr(&unary.arg)?;
                Ok(self.undefined())
            }
            Expr::Unary(unary) => self.unary(unary),
            Expr::Bin(bin) => self.binary_expr(expr, bin),
            Expr::Cond(cond) => self.conditional(expr, cond),
            Expr::Assign(assign) => self.assign(assign),
            Expr::Update(update) => self.update(update),
            Expr::Seq(seq) => {
                let mut value = self.undefined();
                for expr in &seq.exprs {
                    value = self.expr(expr)?;
                }
                Ok(value)
            }
            Expr::Tpl(template) => self.template(template),
            Expr::Call(call) => self.call(expr, call),
            Expr::Arrow(arrow) => {
                let ty = self.checked(expr)?;
                self.closure(&format!("{}.@arrow", self.name), &Source::arrow(arrow), ty)
            }
            Expr::Fn(function) => self.function_expr(expr, function),
            Expr::TsSatisfies(inner) => self.expr(&inner.expr),
            Expr::TsConstAssertion(inner) => self.expr(&inner.expr),
            Expr::TsNonNull(inner) => self.non_null(&inner.expr),
            _ => self.fail(expr.span(), "this kind of expression"),
        }
    }

    fn literal(&mut self, lit: &Lit) -> Lower<Value> {
        Ok(match lit {
            Lit::Num(number) => self.number(number.value),
            Lit::Bool(boolean) => self.boolean(boolean.value),
            Lit::Null(_) => self.body.emit(Op::Null, Type::Null),
            Lit::Str(text) => {
                let text: Wtf8 = text.value.code_points().collect();
                self.body.emit(Op::Strconst(text), Type::Str)
            }
            Lit::BigInt(number) => self.body.emit(Op::Bigconst(number.value.to_string()), Type::BigInt),
            Lit::Regex(_) | Lit::JSXText(_) => return self.fail(lit.span(), "this kind of literal"),
        })
    }

    /// The value of a name, of its type after narrowing.
    fn name(&mut self, expr: &Expr, ident: &Ident) -> Lower<Value> {
        let Some(symbol) = self.cx.referred(ident) else {
            return match &*ident.sym {
                "undefined" => Ok(self.undefined()),
                "NaN" => Ok(self.number(f64::NAN)),
                "Infinity" => Ok(self.number(f64::INFINITY)),
                name => self.fail(ident.span, format!("the global `{name}`")),
            };
        };
        if self.cx.is_function(symbol) {
            return self.function_value(symbol, ident.span);
        }
        let value = self.read(symbol, ident.span)?;
        // The checker gives no type to a read it met before the declaration; nothing narrows it there.
        if self.checked(expr)? == well_known::ERROR {
            return Ok(value);
        }
        let ty = self.type_at(expr)?;
        self.convert(value, &ty, ident.span)
    }

    /// `expr!`: throws `ERR_NULL_ASSERTION` when the value is `null` or `undefined`.
    fn non_null(&mut self, inner: &Expr) -> Lower<Value> {
        let value = self.expr(inner)?;
        let ty = self.ty(value);
        let present: Vec<Type> = self.cx.members(&ty).into_iter().filter(|m| !is_unit(m)).collect();
        if present.is_empty() {
            self.call_runtime("rt_null_assertion_fail", Vec::new());
            self.body.end(Op::Unreachable);
            return Ok(self.undefined());
        }
        let target = self.cx.union(&present);
        if target == ty {
            return Ok(value);
        }
        let (fail, next) = (self.body.block(), self.body.block());
        let absent = self.holds(value, is_unit);
        self.body.branch(absent, fail, next);
        self.body.go_to(fail);
        self.call_runtime("rt_null_assertion_fail", Vec::new());
        self.body.end(Op::Unreachable);
        self.body.go_to(next);
        self.convert(value, &target, inner.span())
    }

    fn conditional(&mut self, expr: &Expr, cond: &CondExpr) -> Lower<Value> {
        let ty = self.type_at(expr)?;
        let (then, otherwise) = (self.body.block(), self.body.block());
        let (join, out) = self.join(ty.clone());
        self.condition(&cond.test, then, otherwise)?;
        for (block, side) in [(then, &cond.cons), (otherwise, &cond.alt)] {
            self.body.go_to(block);
            let value = self.expr_as(side, &ty)?;
            self.body.jump_with(join, value);
        }
        self.body.go_to(join);
        Ok(out)
    }

    /// Goes to `then` when `expr` is true and to `otherwise` when it is not, evaluating only what it needs.
    pub fn condition(&mut self, expr: &Expr, then: BlockId, otherwise: BlockId) -> Lower<()> {
        match bare(expr) {
            Expr::Unary(unary) if unary.op == UnaryOp::Bang => self.condition(&unary.arg, otherwise, then),
            Expr::Bin(BinExpr { op: BinaryOp::LogicalAnd, left, right, .. }) => {
                let next = self.body.block();
                self.condition(left, next, otherwise)?;
                self.body.go_to(next);
                self.condition(right, then, otherwise)
            }
            Expr::Bin(BinExpr { op: BinaryOp::LogicalOr, left, right, .. }) => {
                let next = self.body.block();
                self.condition(left, then, next)?;
                self.body.go_to(next);
                self.condition(right, then, otherwise)
            }
            expr => {
                let value = self.expr(expr)?;
                let truth = self.truthy(value, expr.span())?;
                self.body.branch(truth, then, otherwise);
                Ok(())
            }
        }
    }

    fn binary_expr(&mut self, expr: &Expr, bin: &BinExpr) -> Lower<Value> {
        if matches!(bin.op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) {
            let ty = self.type_at(expr)?;
            let left = self.expr(&bin.left)?;
            return self.logical(bin.op, left, &bin.right, &ty);
        }
        if let Some(value) = self.typeof_test(bin)? {
            return Ok(value);
        }
        let left = self.expr(&bin.left)?;
        let right = self.expr(&bin.right)?;
        self.operator(bin.op, left, right, bin.span)
    }

    /// `left && right`, `left || right` or `left ?? right`, as a `ty`.
    fn logical(&mut self, op: BinaryOp, left: Value, right: &Expr, ty: &Type) -> Lower<Value> {
        let (go_on, stay) = (self.body.block(), self.body.block());
        let (join, out) = self.join(ty.clone());
        let left_type = self.ty(left);
        match op {
            BinaryOp::NullishCoalescing => {
                let absent = self.holds(left, is_unit);
                self.body.branch(absent, go_on, stay);
            }
            op => {
                let truth = self.truthy(left, right.span())?;
                let (then, otherwise) = if op == BinaryOp::LogicalAnd { (go_on, stay) } else { (stay, go_on) };
                self.body.branch(truth, then, otherwise);
            }
        }
        self.body.go_to(stay);
        let kept = self.cx.members(ty);
        if self.cx.members(&left_type).iter().any(|m| kept.contains(m)) {
            let value = self.convert(left, ty, right.span())?;
            self.body.jump_with(join, value);
        } else {
            // The checker saw that the left side always goes on to the right one.
            self.body.end(Op::Unreachable);
        }
        self.body.go_to(go_on);
        let value = self.expr_as(right, ty)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    fn assign(&mut self, assign: &AssignExpr) -> Lower<Value> {
        let AssignTarget::Simple(SimpleAssignTarget::Ident(target)) = &assign.left else {
            return self.fail(assign.left.span(), "an assignment to something other than a name");
        };
        let span = target.id.span;
        let Some(symbol) = self.cx.referred(&target.id) else {
            return self.fail(span, "an assignment to a global");
        };
        let op = match assign.op {
            AssignOp::Assign => {
                let value = self.expr(&assign.right)?;
                self.write(symbol, value, span)?;
                return Ok(value);
            }
            AssignOp::AndAssign => return self.assign_if(symbol, BinaryOp::LogicalAnd, assign),
            AssignOp::OrAssign => return self.assign_if(symbol, BinaryOp::LogicalOr, assign),
            AssignOp::NullishAssign => return self.assign_if(symbol, BinaryOp::NullishCoalescing, assign),
            op => compound(op),
        };
        let left = self.read(symbol, span)?;
        let left = self.present(left, span)?;
        let right = self.expr(&assign.right)?;
        let value = self.operator(op, left, right, assign.span)?;
        self.write(symbol, value, span)?;
        Ok(value)
    }

    /// The value an operator reads from a variable: the checker refuses one that can be `null` or `undefined` there.
    fn present(&mut self, value: Value, span: Span) -> Lower<Value> {
        let ty = self.ty(value);
        let members: Vec<Type> = self.cx.members(&ty).into_iter().filter(|m| !is_unit(m)).collect();
        if members.is_empty() {
            return Ok(value);
        }
        let ty = self.cx.union(&members);
        self.convert(value, &ty, span)
    }

    /// `x &&= y`, `x ||= y` or `x ??= y`, which writes `x` only when it evaluates `y`.
    fn assign_if(&mut self, symbol: usize, op: BinaryOp, assign: &AssignExpr) -> Lower<Value> {
        let span = assign.left.span();
        let left = self.read(symbol, span)?;
        let ty = self.ty(left);
        let (go_on, stay) = (self.body.block(), self.body.block());
        let (join, out) = self.join(ty.clone());
        let go = match op {
            BinaryOp::NullishCoalescing => self.holds(left, is_unit),
            _ => self.truthy(left, span)?,
        };
        let (then, otherwise) = if op == BinaryOp::LogicalOr { (stay, go_on) } else { (go_on, stay) };
        self.body.branch(go, then, otherwise);
        self.body.go_to(stay);
        self.body.jump_with(join, left);
        self.body.go_to(go_on);
        let value = self.expr_as(&assign.right, &ty)?;
        self.write(symbol, value, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    fn update(&mut self, update: &UpdateExpr) -> Lower<Value> {
        let Expr::Ident(ident) = bare(&update.arg) else {
            return self.fail(update.span, "an update of something other than a name");
        };
        let Some(symbol) = self.cx.referred(ident) else { return self.fail(update.span, "an update of a global") };
        let declared = self.read(symbol, ident.span)?;
        let old = self.convert(declared, &Type::F64, ident.span)?;
        let one = self.number(1.0);
        let op = if update.op == UpdateOp::PlusPlus { BinaryOp::Add } else { BinaryOp::Sub };
        let new = self.operator(op, old, one, update.span)?;
        self.write(symbol, new, ident.span)?;
        Ok(if update.prefix { new } else { old })
    }

    fn call(&mut self, expr: &Expr, call: &CallExpr) -> Lower<Value> {
        let Callee::Expr(callee) = &call.callee else { return self.fail(call.span, "this kind of call") };
        if call.args.iter().any(|a| a.spread.is_some()) {
            return self.fail(call.span, "a spread argument");
        }
        let named = match bare(callee) {
            Expr::Ident(ident) => self.cx.referred(ident).filter(|s| self.cx.is_function(*s)),
            Expr::Member(_) => return self.fail(callee.span(), "a call of a method"),
            _ => None,
        };
        let value = if let Some(symbol) = named {
            let (function, signature) = self.function_named(symbol, callee.span())?;
            let args = self.args(call, &signature.params)?;
            self.call_op(Op::Call { function, args }, signature.ret)
        } else {
            let closure = self.expr(callee)?;
            let Type::Closure(signature) = self.ty(closure) else {
                return self.fail(callee.span(), "a call of this value");
            };
            let args = self.args(call, &signature.params)?;
            self.call_op(Op::CallIndirect { closure, args }, signature.ret.clone())
        };
        if self.checked(expr)? == well_known::NEVER {
            self.body.end(Op::Unreachable);
            return Ok(self.undefined());
        }
        Ok(value)
    }

    /// The arguments of a call, each as its parameter takes it, with `undefined` for the ones left out.
    fn args(&mut self, call: &CallExpr, params: &[Type]) -> Lower<Vec<Value>> {
        let mut values = call.args.iter().map(|a| self.expr(&a.expr)).collect::<Lower<Vec<_>>>()?;
        while values.len() < params.len() {
            values.push(self.undefined());
        }
        values.into_iter().zip(params).map(|(value, ty)| self.convert(value, ty, call.span)).collect()
    }
}

/// The operator of a compound assignment.
fn compound(op: AssignOp) -> BinaryOp {
    match op {
        AssignOp::SubAssign => BinaryOp::Sub,
        AssignOp::MulAssign => BinaryOp::Mul,
        AssignOp::DivAssign => BinaryOp::Div,
        AssignOp::ModAssign => BinaryOp::Mod,
        AssignOp::ExpAssign => BinaryOp::Exp,
        AssignOp::LShiftAssign => BinaryOp::LShift,
        AssignOp::RShiftAssign => BinaryOp::RShift,
        AssignOp::ZeroFillRShiftAssign => BinaryOp::ZeroFillRShift,
        AssignOp::BitOrAssign => BinaryOp::BitOr,
        AssignOp::BitXorAssign => BinaryOp::BitXor,
        AssignOp::BitAndAssign => BinaryOp::BitAnd,
        _ => BinaryOp::Add,
    }
}
