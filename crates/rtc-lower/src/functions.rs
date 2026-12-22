//! Functions: their parameters, with defaults, and their result.

use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::ast::{ArrowExpr, ArrowFunctionBody, Expr, Pat, Stmt};
use rtc_swc::common::{Span, Spanned};
use rtc_types::ir::SymbolId;

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::places::Place;

/// The body of a function in the source.
#[derive(Clone, Copy)]
pub(crate) enum Code<'s> {
    Statements(&'s [Stmt]),
    Expression(&'s Expr),
}

/// A function in the source: a declaration, an expression or an arrow.
pub(crate) struct Source<'s> {
    pub span: Span,
    pub params: Vec<&'s Pat>,
    pub code: Code<'s>,
    /// Whether it is `async` or a generator, which phase 3 lowers.
    pub suspends: bool,
}

/// The environment of a closure: its type, and where each captured variable is in it.
pub(crate) struct Environment {
    pub ty: Type,
    pub places: Vec<(SymbolId, Place)>,
}

impl<'s> Source<'s> {
    /// A function declared or written as an expression; none without a body, as in an overload.
    pub fn function(function: &'s rtc_swc::ast::Function) -> Option<Self> {
        Some(Self {
            span: function.span,
            params: function.params.iter().map(|p| &p.pat).collect(),
            code: Code::Statements(&function.body.as_ref()?.stmts),
            suspends: function.is_async || function.is_generator,
        })
    }

    pub fn arrow(arrow: &'s ArrowExpr) -> Self {
        let code = match &*arrow.body {
            ArrowFunctionBody::FunctionBody(body) => Code::Statements(&body.stmts),
            ArrowFunctionBody::Expr(expr) => Code::Expression(expr),
        };
        Self { span: arrow.span, params: arrow.params.iter().collect(), code, suspends: arrow.is_async }
    }
}

impl ModuleCx<'_> {
    /// Refuses a function that suspends.
    pub fn runs_through(&self, source: &Source<'_>) -> Lower<()> {
        if source.suspends { self.fail(source.span, "an `async` function or a generator") } else { Ok(()) }
    }
}

/// Lowers a function into its module, before the functions written inside it.
pub(crate) fn lower(
    cx: &mut ModuleCx<'_>,
    name: String,
    source: &Source<'_>,
    signature: &Signature,
    env: Option<Environment>,
) -> Lower<()> {
    let position = cx.out.functions.len();
    let mut function = FunctionCx::new(cx, name, signature.ret.clone(), source.span);
    if let Some(env) = env {
        function.env = Some(function.body.param(env.ty));
        function.places.extend(env.places);
    }
    let params: Vec<Value> = signature.params.iter().map(|ty| function.body.param(ty.clone())).collect();
    let lowered = match function.code(source, &params) {
        Ok(()) => function.finish(source.span),
        Err(error) => Err(error),
    };
    match lowered {
        Ok(done) => cx.out.functions.insert(position, done),
        Err(error) => {
            // The functions written inside it go with it.
            cx.out.functions.drain(position..);
            return Err(error);
        }
    }
    Ok(())
}

impl FunctionCx<'_, '_> {
    fn code(&mut self, source: &Source<'_>, params: &[Value]) -> Lower<()> {
        for (pat, value) in source.params.iter().zip(params) {
            self.parameter(pat, *value)?;
        }
        match source.code {
            Code::Statements(stmts) => {
                self.block(stmts)?;
                self.end_of_code(source.span)
            }
            Code::Expression(expr) => {
                let value = self.expr(expr)?;
                self.return_value(value, expr.span())
            }
        }
    }

    /// The end of the code of a function, which returns `undefined`.
    fn end_of_code(&mut self, span: Span) -> Lower<()> {
        let ret = self.ret.clone();
        if ret == Type::Void || self.cx.members(&ret).contains(&Type::Undefined) {
            let value = self.undefined();
            return self.return_value(value, span);
        }
        // The checker saw that no path gets here.
        self.body.end(Op::Unreachable);
        Ok(())
    }

    /// Returns `value`.
    pub fn return_value(&mut self, value: Value, span: Span) -> Lower<()> {
        let ret = self.ret.clone();
        let value = if ret == Type::Void { None } else { Some(self.convert(value, &ret, span)?) };
        self.body.end(Op::Return(value));
        Ok(())
    }

    fn parameter(&mut self, pat: &Pat, value: Value) -> Lower<()> {
        let (ident, default) = match pat {
            Pat::Ident(ident) => (ident, None),
            Pat::Assign(assign) => match &*assign.left {
                Pat::Ident(ident) => (ident, Some(&*assign.right)),
                _ => return self.fail(pat.span(), "a pattern in a parameter"),
            },
            _ => return self.fail(pat.span(), "a pattern in a parameter"),
        };
        let symbol = self.open(&ident.id)?;
        let value = match default {
            Some(default) => {
                let ty = self.cx.symbol_type(symbol, ident.span())?;
                self.or_default(value, default, &ty)?
            }
            None => value,
        };
        self.define(symbol, value, ident.span())
    }

    /// `value`, or what `default` gives when it is `undefined`, as a `ty`.
    fn or_default(&mut self, value: Value, default: &Expr, ty: &Type) -> Lower<Value> {
        let (join, out) = self.join(ty.clone());
        let (missing, present) = (self.body.block(), self.body.block());
        let absent = self.holds(value, |member| *member == Type::Undefined);
        self.body.branch(absent, missing, present);
        self.body.go_to(missing);
        let other = self.expr_as(default, ty)?;
        self.body.jump_with(join, other);
        self.body.go_to(present);
        let given = self.convert(value, ty, default.span())?;
        self.body.jump_with(join, given);
        self.body.go_to(join);
        Ok(out)
    }

    /// The name and the signature of a function declared at the top level of a module.
    pub fn function_named(&mut self, symbol: SymbolId, span: Span) -> Lower<(String, Signature)> {
        let info = &self.cx.program().symbols[symbol];
        let signature = self.cx.signature_of(info.ty, span)?;
        let name = self.cx.global_name(symbol);
        if info.file != self.cx.file {
            self.cx.declare(&name, signature.clone());
        }
        Ok((name, signature))
    }
}
