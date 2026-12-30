//! The nodes that `jsx_calls.rs` writes in place of JSX. Each has a span of its own, since the typed IR finds what it
//! knows of a node by its span: it starts where the element does and ends after any file.

use rtc_swc::ast::{
    ArrayLit, ArrowExpr, ArrowFunctionBody, BindingIdent, Bool, CallExpr, Callee, Expr, ExprOrSpread, ExprStmt,
    FunctionBody, Ident, IdentName, KeyValueProp, Lit, MemberExpr, MemberProp, ObjectLit, ParenExpr, Pat, Prop,
    PropName, PropOrSpread, SpreadElement, Stmt, Str, TsEntityName, TsType, TsTypeAnn, TsTypeParamInstantiation,
    TsTypeRef,
};
use rtc_swc::common::{BytePos, Span, SyntaxContext};

/// Makes nodes at the place of one element.
pub(crate) struct Tree {
    at: BytePos,
    made: u32,
}

impl Tree {
    /// Nodes for the element that starts at `at`.
    pub fn new(at: BytePos) -> Self {
        Self { at, made: 0 }
    }

    pub fn span(&mut self) -> Span {
        self.made += 1;
        Span { lo: self.at, hi: BytePos(u32::MAX - self.made) }
    }

    pub fn ident(&mut self, name: &str) -> Ident {
        Ident { span: self.span(), ctxt: SyntaxContext::default(), sym: name.into(), optional: false }
    }

    pub fn name(&mut self, name: &str) -> Expr {
        Expr::Ident(self.ident(name))
    }

    pub fn text(&mut self, text: &str) -> Expr {
        Expr::Lit(Lit::Str(Str { span: self.span(), value: text.into(), raw: None }))
    }

    pub fn truth(&mut self) -> Expr {
        Expr::Lit(Lit::Bool(Bool { span: self.span(), value: true }))
    }

    pub fn member(&mut self, object: Expr, name: &str) -> Expr {
        let prop = MemberProp::Ident(IdentName { span: self.span(), sym: name.into() });
        Expr::Member(MemberExpr { span: self.span(), obj: Box::new(object), prop })
    }

    pub fn call(&mut self, callee: Expr, args: Vec<Expr>, types: Option<Box<TsTypeParamInstantiation>>) -> Expr {
        let args = args.into_iter().map(|expr| ExprOrSpread { spread: None, expr: Box::new(expr) }).collect();
        let span = self.span();
        Expr::Call(CallExpr {
            span,
            ctxt: SyntaxContext::default(),
            callee: Callee::Expr(Box::new(callee)),
            args,
            type_args: types,
        })
    }

    /// The call of one of the functions of the runtime as a statement.
    pub fn write(&mut self, function: &str, args: Vec<Expr>) -> Stmt {
        let callee = self.name(function);
        let call = self.call(callee, args, None);
        Stmt::Expr(ExprStmt { span: self.span(), expr: Box::new(call) })
    }

    /// `(name: type, …) => result`
    pub fn giving(&mut self, params: &[(String, Option<String>)], result: Expr) -> Expr {
        self.arrow(params, ArrowFunctionBody::Expr(Box::new(result)))
    }

    /// `(name: type, …) => { stmts }`
    pub fn doing(&mut self, params: &[(String, Option<String>)], stmts: Vec<Stmt>) -> Expr {
        let body = FunctionBody { span: self.span(), stmts };
        self.arrow(params, ArrowFunctionBody::FunctionBody(body))
    }

    fn arrow(&mut self, params: &[(String, Option<String>)], body: ArrowFunctionBody) -> Expr {
        let params = params.iter().map(|(name, ty)| {
            let type_ann = ty.as_ref().map(|ty| Box::new(self.annotation(ty)));
            Pat::Ident(BindingIdent { id: self.ident(name), type_ann })
        });
        let params = params.collect();
        Expr::Arrow(ArrowExpr {
            span: self.span(),
            ctxt: SyntaxContext::default(),
            params,
            body: Box::new(body),
            is_async: false,
            is_generator: false,
            type_params: None,
            return_type: None,
        })
    }

    fn annotation(&mut self, name: &str) -> TsTypeAnn {
        let type_name = TsEntityName::Ident(self.ident(name));
        let reference = TsTypeRef { span: self.span(), type_name, type_params: None };
        TsTypeAnn { span: self.span(), type_ann: Box::new(TsType::TsTypeRef(reference)) }
    }

    pub fn paren(&mut self, expr: Expr) -> Expr {
        Expr::Paren(ParenExpr { span: self.span(), expr: Box::new(expr) })
    }

    pub fn list(&mut self, elements: Vec<ExprOrSpread>) -> Expr {
        Expr::Array(ArrayLit { span: self.span(), elems: elements.into_iter().map(Some).collect() })
    }

    pub fn object(&mut self, props: Vec<PropOrSpread>) -> Expr {
        Expr::Object(ObjectLit { span: self.span(), props })
    }

    pub fn property(&mut self, name: &str, value: Expr) -> PropOrSpread {
        let key = PropName::Str(Str { span: self.span(), value: name.into(), raw: None });
        PropOrSpread::Prop(Box::new(Prop::KeyValue(KeyValueProp { key, value: Box::new(value) })))
    }

    pub fn spread(&mut self, value: Expr) -> PropOrSpread {
        PropOrSpread::Spread(SpreadElement { dot3_token: self.span(), expr: Box::new(value) })
    }
}
