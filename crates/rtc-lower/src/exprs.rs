//! Expressions: literals, names, assignments, calls, and the ones that choose what they evaluate.

use rtc_ir::text::Wtf8;
use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::ast::{ArrowExpr, BinExpr, BinaryOp, CondExpr, Expr, Ident, Lit, UnaryOp};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{TypeId, well_known};
use rtc_types::ir::SymbolId;

use crate::context::{FunctionCx, Lower};
use crate::coverage::Kind;
use crate::functions::Source;
use crate::stack_places::place_in_stack;
use crate::strings::joined_literals;
use crate::types::is_unit;

/// `expr` without the parentheses around it, nor the type arguments of `f<string>`, which the checker left at `f` and at
/// its call.
pub(crate) fn bare(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(paren) => bare(&paren.expr),
        Expr::TsInstantiation(inner) => bare(&inner.expr),
        expr => expr,
    }
}

impl FunctionCx<'_, '_> {
    /// The value of `expr`.
    pub fn expr(&mut self, expr: &Expr) -> Lower<Value> {
        self.at(expr.span(), |f| {
            f.body.span = f.cx.span(place_in_stack(expr));
            f.covered(Kind::Code, expr.span());
            let value = f.expr_here(expr);
            // Nothing reaches what uses a value there is none of, whatever it is.
            if f.body.is_dead() {
                let ty = f.type_at(expr)?;
                return Ok(f.never(ty));
            }
            let value = f.any_taken(value?, expr)?;
            f.out_of_holder(value, expr)
        })
    }

    /// The value of `expr` as a `ty`.
    pub fn expr_as(&mut self, expr: &Expr, ty: &Type) -> Lower<Value> {
        let value = self.expr(expr)?;
        self.convert(value, ty, expr.span())
    }

    fn expr_here(&mut self, expr: &Expr) -> Lower<Value> {
        if let Some(value) = self.native_literal(expr) {
            return Ok(value);
        }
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
            Expr::Assign(assign) => self.assign(expr, assign),
            Expr::Update(update) => self.update(update),
            Expr::Seq(seq) if self.cx.program().is_function_object(self.cx.file, seq.span) => self.function_object(seq),
            Expr::Seq(seq) => self.sequence(&seq.exprs),
            Expr::TaggedTpl(tagged) => self.tagged_template(expr, tagged),
            Expr::Tpl(template) => self.template(template),
            Expr::Call(call) => self.call(expr, call),
            Expr::Arrow(arrow) => {
                let ty = self.checked(expr)?;
                self.arrow(arrow, ty)
            }
            Expr::Member(member) => self.member(expr, member),
            Expr::New(new) => self.new_object(new),
            Expr::Class(class) => self.class_expr(class, None),
            Expr::This(this) => self.this_value(expr, this.span),
            Expr::SuperProp(prop) => {
                let value = self.super_member(prop)?;
                self.narrowed(expr, value)
            }
            Expr::OptChain(_) => self.chain(expr),
            Expr::Object(object) => self.object_literal(expr, object),
            Expr::Array(array) => self.array_literal(expr, array),
            Expr::Fn(function) => self.function_expr(expr, function),
            Expr::TsSatisfies(inner) => self.expr(&inner.expr),
            Expr::TsConstAssertion(inner) => self.expr(&inner.expr),
            // The checker left its type arguments at the name that it gives them to.
            Expr::TsInstantiation(inner) => self.expr(&inner.expr),
            Expr::Yield(yielded) => self.yield_expr(expr, yielded),
            Expr::Await(wait) => self.awaited(expr, &wait.arg),
            Expr::TsAs(cast) => self.cast_expr(expr, &cast.expr),
            Expr::TsTypeAssertion(cast) => self.cast_expr(expr, &cast.expr),
            Expr::TsNonNull(inner) => self.non_null(&inner.expr),
            _ => self.fail(expr.span(), "this kind of expression"),
        }
    }

    /// The value of the last of `exprs`, which run in their order.
    fn sequence(&mut self, exprs: &[Box<Expr>]) -> Lower<Value> {
        let mut value = self.undefined();
        for expr in exprs {
            value = self.expr(expr)?;
        }
        Ok(value)
    }

    /// The closure of an arrow function of type `ty`. One that the compiler writes for a decorator has a name that the
    /// stacks leave out.
    fn arrow(&mut self, arrow: &ArrowExpr, ty: TypeId) -> Lower<Value> {
        let is_written = self.cx.program().is_written(self.cx.file, arrow.span.hi.0);
        let name = if is_written { "@arrow" } else { "@decorated" };
        self.closure(&format!("{}.{name}", self.name), &Source::arrow(arrow), ty)
    }

    /// The value of `this`, which is `expr`: a class in a static member, and an object in any other.
    fn this_value(&mut self, expr: &Expr, span: Span) -> Lower<Value> {
        let value = if self.scope.is_some_and(|scope| scope.is_static) {
            self.class_value(expr)?.map(|of| self.constructor_value(of, span)).transpose()?
        } else {
            match self.this_object() {
                Some(object) if self.ty(object).is_object() => Some(self.cast(object, &Type::Ptr)),
                Some(value) => Some(self.narrowed(expr, value)?),
                None => None,
            }
        };
        value.map_or_else(|| self.fail(span, "`this` here"), Ok)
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
        if let Some(of) = self.class_value(expr)? {
            return self.constructor_value(of, ident.span);
        }
        if self.cx.is_function(symbol) {
            // Nothing narrows it, and a generic one has here the type arguments the place gives it.
            return self.function_value(symbol, ident.span);
        }
        if let Some(function) = self.cx.generic_function(symbol) {
            return self.generic_value(symbol, function, None, ident.span);
        }
        let value = self.read(symbol, ident.span)?;
        self.narrowed(expr, value)
    }

    /// The value of a binding or of a function of a module.
    pub fn binding(&mut self, symbol: SymbolId, span: Span) -> Lower<Value> {
        if self.cx.is_function(symbol) {
            return self.function_value(symbol, span);
        }
        match self.cx.generic_function(symbol) {
            Some(function) => self.generic_value(symbol, function, None, span),
            None => self.read(symbol, span),
        }
    }

    /// `value`, the one of `expr`, of its type after narrowing.
    pub fn narrowed(&mut self, expr: &Expr, value: Value) -> Lower<Value> {
        // The checker gives no type to a read it met before the declaration; nothing narrows it there.
        if self.cx.program().type_of(self.cx.file, expr).is_none_or(|ty| ty == well_known::ERROR) {
            return Ok(value);
        }
        let checked = self.checked(expr)?;
        if self.cx.is_only_tested(expr.span(), &self.ty(value)) {
            return Ok(self.as_literals(value, checked));
        }
        // The type arguments in force leave no value a condition lets through: `T & string` where `T` is `number`. The
        // types may be wrong there: a text is an `Iterable<T>`, and `typeof` leaves nothing of one.
        if checked == well_known::NEVER {
            let ty = self.ty(value);
            self.is_no("never");
            let value = self.never(ty);
            self.body.kill();
            return Ok(value);
        }
        let value = self.as_literals(value, checked);
        let ty = self.type_at(expr)?;
        if self.cx.shared.told.has(self.cx.shared.model, self.cx.file, expr) {
            self.read_told(expr, value, &ty)?;
        }
        self.only_as_read(value, expr.span())?;
        self.convert_narrowed(value, &ty, expr.span())
    }

    /// `expr!`: throws `ERR_NULL_ASSERTION` when the value is `null` or `undefined`.
    fn non_null(&mut self, inner: &Expr) -> Lower<Value> {
        let value = self.expr(inner)?;
        self.assert_present(value, inner.span())
    }

    /// `value`, which throws `ERR_NULL_ASSERTION` when it is `null` or `undefined`.
    pub fn assert_present(&mut self, value: Value, span: Span) -> Lower<Value> {
        let ty = self.ty(value);
        let present: Vec<Type> = self.cx.members(&ty).into_iter().filter(|m| !is_unit(m)).collect();
        if present.is_empty() {
            self.call_runtime("rt_null_assertion_fail", Vec::new());
            return Ok(self.never(Type::Undefined));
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
        self.convert(value, &target, span)
    }

    /// `value` without `null` and `undefined`, where the checker saw that it is neither.
    pub fn present(&mut self, value: Value, span: Span) -> Lower<Value> {
        let ty = self.ty(value);
        let members: Vec<Type> = self.cx.members(&ty).into_iter().filter(|m| !is_unit(m)).collect();
        if members.is_empty() {
            return Ok(value);
        }
        let ty = self.cx.union(&members);
        self.convert(value, &ty, span)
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
            Expr::Unary(unary) if unary.op == UnaryOp::Bang => {
                self.covered(Kind::Code, unary.span);
                self.condition(&unary.arg, otherwise, then)
            }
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
        if let Some(text) = joined_literals(expr) {
            return Ok(self.body.emit(Op::Strconst(text.into_iter().collect()), Type::Str));
        }
        if let Some(value) = self.typeof_test(bin)? {
            return Ok(value);
        }
        if let Some(value) = self.constructor_test(bin)? {
            return Ok(value);
        }
        if bin.op == BinaryOp::In {
            return self.has_property(bin);
        }
        let left = self.expr(&bin.left)?;
        if bin.op == BinaryOp::InstanceOf {
            return self.instance_of(left, &bin.left, &bin.right);
        }
        let right = self.expr(&bin.right)?;
        let types = [self.checked(&bin.left)?, self.checked(&bin.right)?];
        self.operator(bin.op, [left, right], types, bin.span)
    }

    /// `left && right`, `left || right` or `left ?? right`, as a `ty`.
    fn logical(&mut self, op: BinaryOp, left: Value, right: &Expr, ty: &Type) -> Lower<Value> {
        let (go_on, stay) = (self.body.block(), self.body.block());
        let (join, out) = self.join(ty.clone());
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
        self.keep(left, ty, join, right.span())?;
        self.body.go_to(go_on);
        let value = self.expr_as(right, ty)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }
}
