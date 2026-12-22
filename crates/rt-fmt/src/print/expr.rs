//! Expressions.

use rtc_swc::ast::{
    ArrayLit, ArrowExpr, ArrowFunctionBody, Expr, FnExpr, Lit, MetaPropKind, ObjectLit, ParenExpr, Prop, PropName,
    PropOrSpread, SuperProp, SuperPropExpr, TsType, TsTypeAssertion, YieldExpr,
};
use rtc_swc::common::Spanned;

use crate::doc::{Doc, cat, group, indent, join};
use crate::print::Printer;
use crate::print::list::{BRACES, SQUARE};
use crate::print::literal::Hole;
use crate::print::member::{Link, argument};
use crate::source::{at, end, start};

/// Whether an expression has its own brackets, so that it stays beside what comes before it.
fn bracketed(expr: &Expr) -> bool {
    match expr {
        Expr::Object(_)
        | Expr::Array(_)
        | Expr::Arrow(_)
        | Expr::Fn(_)
        | Expr::Class(_)
        | Expr::Tpl(_)
        | Expr::TaggedTpl(_)
        | Expr::Paren(_) => true,
        Expr::TsAs(cast) => bracketed(&cast.expr),
        Expr::TsConstAssertion(cast) => bracketed(&cast.expr),
        _ => false,
    }
}

impl<'a> Printer<'a> {
    pub fn expr(&mut self, expr: &'a Expr) -> Doc<'a> {
        let lead = self.lead(start(expr));
        let doc = match Link::of(expr) {
            Some(link) => self.chain(link),
            None => self.plain(expr),
        };
        cat(vec![lead, doc])
    }

    fn plain(&mut self, expr: &'a Expr) -> Doc<'a> {
        match expr {
            Expr::Array(array) => self.array(array),
            Expr::Object(object) => self.object(object),
            Expr::Fn(function) => self.fn_expr(function),
            Expr::Unary(unary) => self.unary(unary),
            Expr::Update(update) => self.update(update),
            Expr::Bin(bin) => self.bin(bin),
            Expr::Assign(assign) => self.assign(assign),
            Expr::SuperProp(prop) => self.super_prop(prop),
            Expr::Cond(cond) => self.cond(cond),
            Expr::Call(call) => self.special_call(call),
            Expr::New(new) => self.new_expr(new),
            Expr::Seq(seq) => {
                let parts = seq.exprs.iter().map(|e| self.expr(e)).collect();
                group(join(parts, &cat(vec![Doc::Text(","), Doc::Line])))
            }
            Expr::Ident(ident) => self.ident(ident),
            Expr::Lit(lit) => self.lit(lit),
            Expr::Tpl(tpl) => {
                let holes: Vec<Hole<'a>> = tpl.exprs.iter().map(|e| Hole::Expr(e)).collect();
                self.template(tpl.span, &tpl.quasis, &holes)
            }
            Expr::Arrow(arrow) => self.arrow(arrow),
            Expr::Class(class) => self.class(class.ident.as_ref(), &class.class),
            Expr::Yield(inner) => self.yield_expr(inner),
            Expr::MetaProp(meta) => Doc::Text(match meta.kind {
                MetaPropKind::NewTarget => "new.target",
                MetaPropKind::ImportMeta => "import.meta",
            }),
            Expr::Await(inner) => cat(vec![Doc::Text("await "), self.expr(&inner.arg)]),
            Expr::Paren(paren) => self.paren(paren),
            Expr::JSXElement(element) => self.element(element),
            Expr::JSXFragment(fragment) => self.fragment(fragment),
            other => self.typed(other),
        }
    }

    fn typed(&mut self, expr: &'a Expr) -> Doc<'a> {
        match expr {
            Expr::TsTypeAssertion(cast) => self.assertion(cast),
            Expr::TsConstAssertion(cast) if start(cast.expr.as_ref()) > at(cast.span.lo) => {
                cat(vec![Doc::Text("<const>"), self.expr(&cast.expr)])
            }
            Expr::TsConstAssertion(cast) => {
                let inner = self.expr(&cast.expr);
                cat(vec![inner, Doc::Text(" as const"), self.tail(at(cast.span.hi))])
            }
            Expr::TsAs(cast) => self.cast(&cast.expr, " as ", &cast.type_ann),
            Expr::TsSatisfies(cast) => self.cast(&cast.expr, " satisfies ", &cast.type_ann),
            other => Doc::Text(self.source.slice(other.span())),
        }
    }

    pub fn cast(&mut self, expr: &'a Expr, operator: &'static str, ty: &'a TsType) -> Doc<'a> {
        cat(vec![self.expr(expr), Doc::Text(operator), self.ty(ty)])
    }

    pub fn assertion(&mut self, cast: &'a TsTypeAssertion) -> Doc<'a> {
        cat(vec![Doc::Text("<"), self.angled(&cast.type_ann), Doc::Text(">"), self.expr(&cast.expr)])
    }

    pub fn super_prop(&mut self, prop: &'a SuperPropExpr) -> Doc<'a> {
        let prop = match &prop.prop {
            SuperProp::Ident(name) => cat(vec![Doc::Text("."), self.name(name.span, &name.sym)]),
            SuperProp::Computed(computed) => self.computed(&computed.expr, at(prop.span.hi) - 1),
        };
        cat(vec![Doc::Text("super"), prop])
    }

    pub fn paren(&mut self, paren: &'a ParenExpr) -> Doc<'a> {
        let commented = self.commented(start(paren.expr.as_ref()));
        let doc = cat(vec![self.level(&paren.expr), self.tail(at(paren.span.hi) - 1)]);
        if bracketed(&paren.expr) && !commented {
            return cat(vec![Doc::Text("("), doc, Doc::Text(")")]);
        }
        group(cat(vec![Doc::Text("("), indent(cat(vec![Doc::Soft, doc])), Doc::Soft, Doc::Text(")")]))
    }

    fn yield_expr(&mut self, inner: &'a YieldExpr) -> Doc<'a> {
        let word = Doc::Text(if inner.delegate { "yield*" } else { "yield" });
        match &inner.arg {
            Some(arg) => cat(vec![word, Doc::Text(" "), self.expr(arg)]),
            None => word,
        }
    }

    fn fn_expr(&mut self, function: &'a FnExpr) -> Doc<'a> {
        self.named_function(function.ident.as_ref(), &function.function)
    }

    fn arrow(&mut self, arrow: &'a ArrowExpr) -> Doc<'a> {
        let mut parts = Vec::new();
        let mut from = at(arrow.span.lo);
        if arrow.is_async {
            parts.push(Doc::Text("async "));
            from = self.source.token(from + "async".len());
        }
        if let Some(types) = &arrow.type_params {
            parts.push(self.arrow_type_params(types));
            from = end(types.as_ref());
        }
        parts.push(self.arrow_params(&arrow.params, from));
        parts.push(self.type_ann(arrow.return_type.as_deref()));
        parts.push(Doc::Text(" =>"));
        match arrow.body.as_ref() {
            ArrowFunctionBody::FunctionBody(body) => parts.push(self.function_body(body)),
            ArrowFunctionBody::Expr(body) if bracketed(body) && !self.commented(start(body.as_ref())) => {
                parts.extend([Doc::Text(" "), self.expr(body)]);
            }
            ArrowFunctionBody::Expr(body) => {
                let doc = self.level(body);
                parts.push(group(indent(cat(vec![Doc::Line, doc]))));
            }
        }
        cat(parts)
    }

    fn array(&mut self, array: &'a ArrayLit) -> Doc<'a> {
        let close = at(array.span.hi) - 1;
        let numbers = array.elems.len() > 1
            && !self.commented(close)
            && array.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none() && is_number(&e.expr)));
        let brackets = if numbers { SQUARE.filled() } else { SQUARE };
        self.with_holes(brackets, &array.elems, at(array.span.lo) + 1, close, argument, Self::spread)
    }

    pub fn object(&mut self, object: &'a ObjectLit) -> Doc<'a> {
        let close = at(object.span.hi) - 1;
        self.list(BRACES, &object.props, close, |p| (start(p), end(p)), Self::prop)
    }

    fn prop(&mut self, prop: &'a PropOrSpread) -> Doc<'a> {
        let prop = match prop {
            PropOrSpread::Spread(spread) => return cat(vec![Doc::Text("..."), self.expr(&spread.expr)]),
            PropOrSpread::Prop(prop) => prop.as_ref(),
        };
        match prop {
            Prop::Shorthand(ident) => self.ident(ident),
            Prop::KeyValue(pair) => {
                let key = self.prop_name(&pair.key);
                cat(vec![key, self.assigned(":", &pair.value)])
            }
            Prop::Assign(pair) => cat(vec![self.ident(&pair.key), Doc::Text(" "), self.assigned("=", &pair.value)]),
            Prop::Getter(getter) => {
                let key = self.prop_name(&getter.key);
                cat(vec![Doc::Text("get "), key, self.signature(&getter.function, end(&getter.key))])
            }
            Prop::Setter(setter) => {
                let key = self.prop_name(&setter.key);
                cat(vec![Doc::Text("set "), key, self.signature(&setter.function, end(&setter.key))])
            }
            Prop::Method(method) => {
                let function = &method.function;
                let marks = function_marks(function.is_async, function.is_generator);
                let key = self.prop_name(&method.key);
                cat(vec![Doc::Text(marks), key, self.signature(function, end(&method.key))])
            }
        }
    }

    pub fn prop_name(&mut self, name: &'a PropName) -> Doc<'a> {
        let lead = self.lead(start(name));
        let doc = match name {
            PropName::Ident(ident) => self.name(ident.span, &ident.sym),
            PropName::Str(str) => self.string(str),
            PropName::Computed(computed) => self.computed(&computed.expr, at(computed.span.hi) - 1),
            other => Doc::Text(self.source.slice(other.span())),
        };
        cat(vec![lead, doc])
    }
}

/// What comes before the name of a method.
pub const fn function_marks(is_async: bool, is_generator: bool) -> &'static str {
    match (is_async, is_generator) {
        (false, false) => "",
        (true, false) => "async ",
        (false, true) => "*",
        (true, true) => "async *",
    }
}

fn is_number(expr: &Expr) -> bool {
    match expr {
        Expr::Lit(Lit::Num(_) | Lit::BigInt(_)) => true,
        Expr::Unary(unary) => matches!(unary.arg.as_ref(), Expr::Lit(Lit::Num(_) | Lit::BigInt(_))),
        _ => false,
    }
}
