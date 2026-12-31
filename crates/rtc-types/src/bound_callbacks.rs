//! The last argument of `items.map(f, thisArg)` and of the other members of the library that take it: `std/lang/` calls
//! the function without a `this`, so one that declares it goes as `f.bind(thisArg)`.

use rtc_swc::ast::{CallExpr, Callee, Expr, ExprOrSpread, IdentName, MemberExpr, MemberProp};
use rtc_swc::common::{Span, Spanned};

use crate::intern::{Signature, Type, TypeId, well_known};
use crate::ir::Program;
use crate::strict_rules::strip;

/// The name that the library gives to the parameter.
const THIS_ARG: &str = "thisArg";
/// The method of an array whose parameter has a type of its own. That of the others is `any`, which no program writes.
const TYPED: &str = "flatMap";
const BIND: &str = "bind";

/// Binds the function that `call`, in `file`, gives to a member of the library with a `this`.
pub(crate) fn bind(program: &mut Program, file: usize, call: &mut CallExpr) {
    if call.args.len() < 2 || call.args.iter().any(|arg| arg.spread.is_some()) || !takes_this(program, file, call) {
        return;
    }
    let function = &call.args[call.args.len() - 2].expr;
    let Some((bind, bound)) = types_of(program, file, function) else { return };
    let Some(this) = call.args.pop() else { return };
    let Some(function) = call.args.pop() else { return };
    let span = Span { lo: function.expr.span().lo, hi: this.expr.span().hi };
    let name = IdentName { span: this.expr.span(), sym: BIND.into() };
    let member = MemberExpr {
        span: Span { lo: span.lo, hi: this.expr.span().lo },
        obj: function.expr,
        prop: MemberProp::Ident(name),
    };
    let member = Expr::Member(member);
    program.set_type(file, &member, bind);
    let callee = Callee::Expr(Box::new(member));
    let made = CallExpr { span, ctxt: call.ctxt, callee, args: vec![this], type_args: None };
    let made = Expr::Call(made);
    program.set_type(file, &made, bound);
    call.args.push(ExprOrSpread { spread: None, expr: Box::new(made) });
}

/// Whether the last argument of `call` is the `this` of the function before it.
fn takes_this(program: &mut Program, file: usize, call: &CallExpr) -> bool {
    let Callee::Expr(callee) = &call.callee else { return false };
    let Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) = strip(callee) else { return false };
    let is_list = program.type_of(file, obj).is_some_and(|ty| {
        let ty = program.types.expand(ty);
        matches!(program.types.get(ty), Type::Array { .. } | Type::Tuple { .. })
    });
    let is_typed = is_list && &*name.sym == TYPED;
    let last = call.args.len() - 1;
    let is_this = |signature: &Signature| {
        let param = signature.params.get(last);
        param.is_some_and(|param| param.name == THIS_ARG && (is_typed || param.ty == well_known::ERROR))
    };
    signatures(program, file, callee).iter().any(is_this)
}

/// The types of the member `bind` of `function` and of what a call of it gives, when it declares the type of `this`.
fn types_of(program: &mut Program, file: usize, function: &Expr) -> Option<(TypeId, TypeId)> {
    let calls = signatures(program, file, function);
    let [only] = calls.as_slice() else { return None };
    only.this?;
    let bound = Type::Object { properties: Vec::new(), calls: vec![Signature { this: None, ..only.clone() }] };
    Some((program.types.function_member(&calls, BIND)?, program.types.intern(bound)))
}

/// The signatures of `function`.
fn signatures(program: &mut Program, file: usize, function: &Expr) -> Vec<Signature> {
    let Some(ty) = program.type_of(file, function) else { return Vec::new() };
    let ty = program.types.without_undefined(ty);
    let ty = program.types.expand(ty);
    match program.types.get(ty) {
        Type::Object { calls, .. } => calls.clone(),
        _ => Vec::new(),
    }
}
