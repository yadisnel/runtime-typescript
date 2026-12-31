//! `globalThis`: `globalThis.Math` is the global `Math`, and `"File" in globalThis` a constant. The object itself has no
//! fixed shape, so any other use of it is an error (`strict::global-object`).

use rtc_swc::ast::{BinExpr, BinaryOp, Bool, Expr, Ident, Lit, MemberExpr, MemberProp, Str, UnaryExpr, UnaryOp};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk_mut::change_expressions;

use crate::binder::Checker;
use crate::builtins;
use crate::detached::is_function;
use crate::intern::well_known;
use crate::ir::{ModuleIr, Program};
use crate::lang::GLOBAL;
use crate::strict_rules::{Rules, strip};

/// The globals that are objects with members and no function.
const NAMESPACES: [&str; 5] = [GLOBAL, "Intl", "JSON", "Math", "console"];

/// The global functions and classes that no module of the toolchain declares under their name.
const FUNCTIONS: [&str; 8] = ["Array", "BigInt", "Boolean", "Number", "Object", "Promise", "String", "Symbol"];

impl Checker {
    /// Records whether the global scope has the name on the left of `"name" in globalThis`.
    pub(crate) fn record_global_test(&mut self, test: &BinExpr) {
        let Some(name) = tested(test).filter(|_| self.lookup(GLOBAL).is_none()) else { return };
        if name == GLOBAL || builtins::GLOBALS.contains(&name) || self.has_library_value(name) {
            self.ir.global_tests.insert((self.file, test.span));
        }
    }
}

/// The name on the left of `"name" in globalThis`, whatever `globalThis` is there.
fn tested(test: &BinExpr) -> Option<&str> {
    let (BinaryOp::In, Expr::Lit(Lit::Str(name)), Expr::Ident(object)) =
        (test.op, strip(&test.left), strip(&test.right))
    else {
        return None;
    };
    if &*object.sym == GLOBAL { name.value.as_str() } else { None }
}

/// Notes the uses of `globalThis` that `expr` makes and rt has, and reports `expr` when it is any other.
pub(crate) fn rule(rules: &mut Rules<'_>, expr: &Expr) {
    match expr {
        Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. })
            if rules.is_global(obj, GLOBAL) && &*name.sym != GLOBAL =>
        {
            rules.settled.push(strip(obj).span());
        }
        Expr::Bin(test) if tested(test).is_some() => rules.settled.push(strip(&test.right).span()),
        Expr::Unary(unary) if unary.op == UnaryOp::TypeOf && rules.is_global(&unary.arg, GLOBAL) => {
            rules.settled.push(strip(&unary.arg).span());
        }
        Expr::Ident(ident) if rules.is_global(expr, GLOBAL) && !rules.settled.contains(&ident.span) => {
            let message = "'globalThis' as a value has members that only runs tell".to_owned();
            rules.emit_at("strict::global-object", ident.span, message, "the global object as a value".to_owned());
        }
        _ => {}
    }
}

/// Makes each `globalThis.name` of `modules` the global of that name, each test of a name in it a constant, and each
/// `typeof` of a global that has no value of its own the text it gives.
pub(crate) fn change(program: &mut Program, modules: &mut [ModuleIr]) {
    for module in modules {
        let mut globals = Globals { program, file: module.file };
        change_expressions(&mut module.ast, &mut |expr| globals.change(expr));
    }
}

struct Globals<'p> {
    program: &'p mut Program,
    file: usize,
}

impl Globals<'_> {
    fn change(&mut self, expr: &mut Expr) {
        let changed = match &*expr {
            Expr::Member(member) => self.member(member),
            Expr::Bin(test) if tested(test).is_some() && self.global(&test.right) == Some(GLOBAL) => {
                let value = self.program.has_global(self.file, test.span);
                Some(Expr::Lit(Lit::Bool(Bool { span: test.span, value })))
            }
            Expr::Unary(unary) => self.type_of(unary),
            _ => None,
        };
        let Some(changed) = changed else { return };
        let known = match &changed {
            Expr::Lit(Lit::Bool(_)) => Some(well_known::BOOLEAN),
            Expr::Lit(_) => Some(well_known::STRING),
            _ => self.program.type_of(self.file, expr),
        };
        if let Some(ty) = known {
            self.program.set_type(self.file, &changed, ty);
        }
        *expr = changed;
    }

    /// `globalThis.name` as `name`.
    fn member(&self, member: &MemberExpr) -> Option<Expr> {
        let MemberProp::Ident(name) = &member.prop else { return None };
        (self.global(&member.obj)? == GLOBAL).then(|| Expr::Ident(Ident::from(name.clone())))
    }

    /// `typeof` of a global that has no value in the program.
    fn type_of(&self, unary: &UnaryExpr) -> Option<Expr> {
        let name = self.global(&unary.arg).filter(|_| unary.op == UnaryOp::TypeOf)?;
        let given = if NAMESPACES.contains(&name) {
            "object"
        } else if FUNCTIONS.contains(&name) || self.is_function(&unary.arg) {
            "function"
        } else {
            return None;
        };
        Some(text(given, unary.span))
    }

    fn is_function(&self, expr: &Expr) -> bool {
        let ty = self.program.type_of(self.file, expr);
        ty.is_some_and(|ty| ty != well_known::ERROR && is_function(&mut self.program.types.clone(), ty))
    }

    /// The name of the global that `expr` reads.
    fn global<'e>(&self, expr: &'e Expr) -> Option<&'e str> {
        let Expr::Ident(name) = strip(expr) else { return None };
        self.program.symbol_of(self.file, name).is_none().then_some(&*name.sym)
    }
}

/// The string literal `value`, in the place of what is at `span`.
pub(crate) fn text(value: &str, span: Span) -> Expr {
    Expr::Lit(Lit::Str(Str { span, value: value.into(), raw: None }))
}
