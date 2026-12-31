//! The nodes that the emitter makes. A name that starts with `@` is one that no program can write: `@fits` is what the
//! runtime of the browser exports as `fits`, and `@1` is a variable of the emitter.

use rtc_swc::ast::{
    ArrayLit, ArrowExpr, ArrowFunctionBody, AssignExpr, AssignOp, AssignTarget, BigInt, BigIntValue, BinExpr, BinaryOp,
    BindingIdent, Bool, CallExpr, Callee, ComputedPropName, CondExpr, Expr, ExprOrSpread, ExprStmt, Function,
    FunctionBody, GetterProp, Ident, IdentName, KeyValueProp, Lit, MemberExpr, MemberProp, NewExpr, Null, Number,
    ObjectLit, Pat, Prop, PropName, PropOrSpread, ReturnStmt, SpreadElement, Stmt, Str, UnaryExpr, UnaryOp, VarDecl,
    VarDeclKind, VarDeclarator,
};
use rtc_swc::common::{DUMMY_SP, SyntaxContext};

pub(crate) fn ident(name: &str) -> Ident {
    Ident { span: DUMMY_SP, ctxt: SyntaxContext::default(), sym: name.into(), optional: false }
}

pub(crate) fn name(name: &str) -> Expr {
    Expr::Ident(ident(name))
}

pub(crate) fn text(text: &str) -> Expr {
    Expr::Lit(Lit::Str(string(text)))
}

pub(crate) fn string(text: &str) -> Str {
    Str { span: DUMMY_SP, value: text.into(), raw: None }
}

pub(crate) fn truth(value: bool) -> Expr {
    Expr::Lit(Lit::Bool(Bool { span: DUMMY_SP, value }))
}

pub(crate) fn number(value: f64) -> Expr {
    Expr::Lit(Lit::Num(Number { span: DUMMY_SP, value, raw: None }))
}

/// `5n`
pub(crate) fn long(value: i128) -> Expr {
    let value = BigIntValue::parse_bytes(value.to_string().as_bytes(), 10).unwrap_or_default();
    Expr::Lit(Lit::BigInt(BigInt { span: DUMMY_SP, value: Box::new(value), raw: None }))
}

pub(crate) fn given(args: Vec<Expr>) -> Vec<ExprOrSpread> {
    args.into_iter().map(|expr| ExprOrSpread { spread: None, expr: Box::new(expr) }).collect()
}

pub(crate) fn call(callee: Expr, args: Vec<Expr>) -> Expr {
    Expr::Call(CallExpr {
        span: DUMMY_SP,
        ctxt: SyntaxContext::default(),
        callee: Callee::Expr(Box::new(callee)),
        args: given(args),
        type_args: None,
    })
}

/// The call of a function that the runtime of the browser exports.
pub(crate) fn runtime(function: &str, args: Vec<Expr>) -> Expr {
    call(name(&format!("@{function}")), args)
}

/// `object.method(args)`, where `object` is a global of JavaScript.
pub(crate) fn global(object: &str, method: &str, args: Vec<Expr>) -> Expr {
    call(member(name(object), method), args)
}

pub(crate) fn member(object: Expr, property: &str) -> Expr {
    let prop = if is_name(property) {
        MemberProp::Ident(IdentName { span: DUMMY_SP, sym: property.into() })
    } else {
        MemberProp::Computed(ComputedPropName { span: DUMMY_SP, expr: Box::new(text(property)) })
    };
    Expr::Member(MemberExpr { span: DUMMY_SP, obj: Box::new(object), prop })
}

/// Whether `text` can be written as a name after a point. Every word can.
pub(crate) fn is_name(text: &str) -> bool {
    let is_first = |c: char| c.is_ascii_alphabetic() || c == '_' || c == '$';
    text.starts_with(is_first) && text.chars().all(|c| is_first(c) || c.is_ascii_digit())
}

pub(crate) fn binary(op: BinaryOp, left: Expr, right: Expr) -> Expr {
    Expr::Bin(BinExpr { span: DUMMY_SP, op, left: Box::new(left), right: Box::new(right) })
}

pub(crate) fn unary(op: UnaryOp, arg: Expr) -> Expr {
    Expr::Unary(UnaryExpr { span: DUMMY_SP, op, arg: Box::new(arg) })
}

pub(crate) fn assign(left: AssignTarget, right: Expr) -> Expr {
    Expr::Assign(AssignExpr { span: DUMMY_SP, op: AssignOp::Assign, left, right: Box::new(right) })
}

pub(crate) fn list(elements: Vec<ExprOrSpread>) -> Expr {
    Expr::Array(ArrayLit { span: DUMMY_SP, elems: elements.into_iter().map(Some).collect() })
}

pub(crate) fn statement(expr: Expr) -> Stmt {
    Stmt::Expr(ExprStmt { span: DUMMY_SP, expr: Box::new(expr) })
}

pub(crate) fn give(expr: Expr) -> Stmt {
    Stmt::Return(ReturnStmt { span: DUMMY_SP, arg: Some(Box::new(expr)) })
}

pub(crate) fn binding(name: &str) -> Pat {
    Pat::Ident(BindingIdent { id: ident(name), type_ann: None })
}

/// `const name = value;`
pub(crate) fn constant(name: &str, value: Expr) -> Stmt {
    declared(vec![(ident(name), value)])
}

/// `const a = …, b = …;`
pub(crate) fn declared(all: Vec<(Ident, Expr)>) -> Stmt {
    let decls = all.into_iter().map(|(id, value)| VarDeclarator {
        span: DUMMY_SP,
        name: Pat::Ident(BindingIdent { id, type_ann: None }),
        init: Some(Box::new(value)),
        definite: false,
    });
    Stmt::Decl(rtc_swc::ast::Decl::Var(Box::new(VarDecl {
        span: DUMMY_SP,
        ctxt: SyntaxContext::default(),
        kind: VarDeclKind::Const,
        declare: false,
        decls: decls.collect(),
    })))
}

fn arrow(params: &[&str], body: ArrowFunctionBody) -> Expr {
    Expr::Arrow(ArrowExpr {
        span: DUMMY_SP,
        ctxt: SyntaxContext::default(),
        params: params.iter().map(|param| binding(param)).collect(),
        body: Box::new(body),
        is_async: false,
        is_generator: false,
        type_params: None,
        return_type: None,
    })
}

/// `(params) => value`
pub(crate) fn giving(params: &[&str], value: Expr) -> Expr {
    arrow(params, ArrowFunctionBody::Expr(Box::new(value)))
}

/// `(param) => value`, where `param` has its number.
pub(crate) fn giving_of(param: Ident, value: Expr) -> Expr {
    let mut made = giving(&[&param.sym], value);
    if let Expr::Arrow(arrow) = &mut made {
        arrow.params = vec![Pat::Ident(BindingIdent { id: param, type_ann: None })];
    }
    made
}

/// `(params) => { stmts }`
pub(crate) fn doing(params: &[&str], stmts: Vec<Stmt>) -> Expr {
    arrow(params, ArrowFunctionBody::FunctionBody(FunctionBody { span: DUMMY_SP, stmts }))
}

pub(crate) fn object(props: Vec<PropOrSpread>) -> Expr {
    Expr::Object(ObjectLit { span: DUMMY_SP, props })
}

pub(crate) fn key(name: &str) -> PropName {
    if is_name(name) {
        PropName::Ident(IdentName { span: DUMMY_SP, sym: name.into() })
    } else {
        PropName::Str(string(name))
    }
}

pub(crate) fn property(name: &str, value: Expr) -> PropOrSpread {
    PropOrSpread::Prop(Box::new(Prop::KeyValue(KeyValueProp { key: key(name), value: Box::new(value) })))
}

/// `get name() { return value; }`
pub(crate) fn getter(name: &str, value: Expr) -> PropOrSpread {
    let function = Function {
        this_param: None,
        params: Vec::new(),
        decorators: Vec::new(),
        span: DUMMY_SP,
        ctxt: SyntaxContext::default(),
        body: Some(FunctionBody { span: DUMMY_SP, stmts: vec![give(value)] }),
        is_generator: false,
        is_async: false,
        type_params: None,
        return_type: None,
    };
    let getter = GetterProp { span: DUMMY_SP, key: key(name), function: Box::new(function) };
    PropOrSpread::Prop(Box::new(Prop::Getter(getter)))
}

pub(crate) fn spread(value: Expr) -> PropOrSpread {
    PropOrSpread::Spread(SpreadElement { dot3_token: DUMMY_SP, expr: Box::new(value) })
}

pub(crate) fn null() -> Expr {
    Expr::Lit(Lit::Null(Null { span: DUMMY_SP }))
}

/// `test ? then : or`
pub(crate) fn choice(test: Expr, then: Expr, or: Expr) -> Expr {
    Expr::Cond(CondExpr { span: DUMMY_SP, test: Box::new(test), cons: Box::new(then), alt: Box::new(or) })
}

/// `new class(args)`
pub(crate) fn made(class: &str, args: Vec<Expr>) -> Expr {
    let args = Some(args.into_iter().map(one).collect());
    Expr::New(NewExpr { callee: Box::new(name(class)), args, ..NewExpr::default() })
}

/// `object[key]`
pub(crate) fn at(object: Expr, key: Expr) -> Expr {
    let prop = MemberProp::Computed(ComputedPropName { span: DUMMY_SP, expr: Box::new(key) });
    Expr::Member(MemberExpr { span: DUMMY_SP, obj: Box::new(object), prop })
}

/// An element of a list, or an argument.
pub(crate) fn one(value: Expr) -> ExprOrSpread {
    ExprOrSpread { spread: None, expr: Box::new(value) }
}

/// `...values` in a list.
pub(crate) fn every(values: Expr) -> ExprOrSpread {
    ExprOrSpread { spread: Some(DUMMY_SP), expr: Box::new(values) }
}
