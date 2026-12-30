//! Enums as objects of JavaScript. A constant member is its value where the code reads it, so the object stays only when
//! something else needs it.

use rtc_swc::ast::{
    AssignTarget, ComputedPropName, Decl, Expr, Ident, KeyValueProp, Lit, MemberExpr, MemberProp, Prop, PropName,
    PropOrSpread, SimpleAssignTarget, Stmt, TsEnumDecl, TsEnumMemberId,
};
use rtc_swc::common::{DUMMY_SP, SyntaxContext};
use rtc_syntax::walk_mut::change_expression;
use rtc_types::intern::{Interner, Type, TypeId};
use rtc_types::ir::{EnumIr, Program};

use crate::tree;

/// What is known of the enum of a declaration.
struct Known<'p> {
    program: &'p Program,
    of: &'p EnumIr,
    name: &'p Ident,
}

/// The value of the member of an enum that `expr` reads, when it is constant.
pub(crate) fn constant(program: &Program, file: usize, expr: &Expr) -> Option<Expr> {
    let Expr::Member(member) = expr else { return None };
    let Expr::Ident(_) = member.obj.as_ref() else { return None };
    program.enum_of(program.type_of(file, &member.obj)?)?;
    value(&program.types, program.type_of(file, expr)?)
}

/// The value of the member of an enum of type `ty`, when it is constant.
fn value(types: &Interner, ty: TypeId) -> Option<Expr> {
    let Type::EnumMember { value, .. } = types.get(ty) else { return None };
    match types.get(*value) {
        Type::NumberLiteral(bits) => {
            let value = f64::from_bits(*bits);
            let number = tree::number(value.abs());
            Some(if value.is_sign_negative() { tree::unary(rtc_swc::ast::UnaryOp::Minus, number) } else { number })
        }
        Type::StringLiteral(text) => Some(tree::text(text)),
        _ => None,
    }
}

/// The constant with the object of the enum of `decl`, or a declaration of nothing, and the statements that give the
/// computed members their values.
pub(crate) fn object(program: &Program, file: usize, decl: &TsEnumDecl) -> (Decl, Vec<Stmt>) {
    let nothing = || Decl::Var(Box::default());
    let found = program.enums.iter().find(|of| of.file == file && of.decls.contains(&decl.id.span));
    let Some(of) = found.filter(|_| !decl.is_const) else { return (nothing(), Vec::new()) };
    let known = Known { program, of, name: &decl.id };
    let after = known.computed(decl);
    if of.decls.first() != Some(&decl.id.span) {
        return (nothing(), after);
    }
    let Stmt::Decl(made) = tree::declared(vec![(decl.id.clone(), known.constants())]) else {
        return (nothing(), after);
    };
    (made, after)
}

impl Known<'_> {
    fn value(&self, member: &str) -> Option<Expr> {
        let (_, ty) = self.of.members.iter().find(|(name, _)| name == member)?;
        value(&self.program.types, *ty)
    }

    /// The object of the constant members, and the name of each number.
    fn constants(&self) -> Expr {
        let mut props = Vec::new();
        for (name, _) in &self.of.members {
            // A computed member has its place in the order of the properties before its value.
            let Some(value) = self.value(name) else {
                props.push(tree::property(name, tree::number(0.0)));
                continue;
            };
            props.push(tree::property(name, value.clone()));
            if !matches!(value, Expr::Lit(Lit::Str(_))) {
                let key = match value {
                    Expr::Lit(Lit::Num(number)) => PropName::Num(number),
                    value => PropName::Computed(ComputedPropName { span: DUMMY_SP, expr: Box::new(value) }),
                };
                let name = KeyValueProp { key, value: Box::new(tree::text(name)) };
                props.push(PropOrSpread::Prop(Box::new(Prop::KeyValue(name))));
            }
        }
        tree::object(props)
    }

    /// `E[E.name = value] = "name"`
    fn computed(&self, decl: &TsEnumDecl) -> Vec<Stmt> {
        let mut out = Vec::new();
        for member in &decl.members {
            let name = match &member.id {
                TsEnumMemberId::Ident(name) => name.sym.to_string(),
                TsEnumMemberId::Str(text) => text.value.to_string_lossy().into_owned(),
            };
            let (None, Some(init)) = (self.value(&name), &member.init) else { continue };
            let mut value = init.as_ref().clone();
            change_expression(&mut value, &mut |expr| self.qualify(expr));
            let Expr::Member(target) = self.read(&name) else { continue };
            let given = tree::assign(AssignTarget::Simple(SimpleAssignTarget::Member(target)), value);
            let reverse = MemberExpr {
                span: DUMMY_SP,
                obj: Box::new(self.object_name()),
                prop: MemberProp::Computed(ComputedPropName { span: DUMMY_SP, expr: Box::new(given) }),
            };
            let target = AssignTarget::Simple(SimpleAssignTarget::Member(reverse));
            out.push(tree::statement(tree::assign(target, tree::text(&name))));
        }
        out
    }

    /// Makes the bare name of a member a read of it.
    fn qualify(&self, expr: &mut Expr) {
        let Expr::Ident(name) = &*expr else { return };
        let is_member = self.of.members.iter().any(|(member, _)| **member == *name.sym);
        if is_member && self.program.symbol_of(self.of.file, name).is_none() {
            *expr = self.value(&name.sym).unwrap_or_else(|| self.read(&name.sym));
        }
    }

    fn object_name(&self) -> Expr {
        Expr::Ident(Ident { ctxt: SyntaxContext::default(), ..self.name.clone() })
    }

    fn read(&self, member: &str) -> Expr {
        tree::member(self.object_name(), member)
    }
}
