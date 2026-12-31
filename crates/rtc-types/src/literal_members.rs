//! The members with their name in brackets, `list["slice"]`, which are those with it after a dot. The strict rules and
//! what comes after the checker read one form only. The checker reads the text as it is, since the official compiler lets
//! brackets reach a private member.

use rtc_swc::ast::{
    AssignTarget, Expr, IdentName, Lit, MemberExpr, MemberProp, Module, OptChainBase, SimpleAssignTarget,
};
use rtc_syntax::walk_mut::change_expressions;

use crate::strict_rules::strip;
use crate::walk::{Visit, walk_expr, walk_module};

/// The name that `prop` writes in brackets, when it could go after a dot.
fn in_brackets(prop: &MemberProp) -> Option<IdentName> {
    let MemberProp::Computed(key) = prop else { return None };
    let Expr::Lit(Lit::Str(text)) = strip(&key.expr) else { return None };
    let name = text.value.as_str()?;
    let is_part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '$');
    let is_name = name.chars().all(is_part) && name.starts_with(|c: char| !c.is_ascii_digit());
    is_name.then(|| IdentName { span: text.span, sym: name.into() })
}

/// The member that `expr` reads, writes or calls.
fn member_of(expr: &Expr) -> Option<&MemberExpr> {
    match expr {
        Expr::Member(member) => Some(member),
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Member(member) => Some(member),
            OptChainBase::Call(_) => None,
        },
        Expr::Assign(assign) => match &assign.left {
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => Some(member),
            _ => None,
        },
        _ => None,
    }
}

fn member_of_mut(expr: &mut Expr) -> Option<&mut MemberExpr> {
    match expr {
        Expr::Member(member) => Some(member),
        Expr::OptChain(chain) => match chain.base.as_mut() {
            OptChainBase::Member(member) => Some(member),
            OptChainBase::Call(_) => None,
        },
        Expr::Assign(assign) => match &mut assign.left {
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => Some(member),
            _ => None,
        },
        _ => None,
    }
}

struct Finder(bool);

impl<'a> Visit<'a> for Finder {
    fn expr(&mut self, expr: &'a Expr) {
        self.0 = self.0 || member_of(expr).is_some_and(|member| in_brackets(&member.prop).is_some());
        walk_expr(self, expr);
    }
}

/// Writes after a dot each name of `module` in brackets.
pub(crate) fn after_dots(module: &mut Module) {
    change_expressions(module, &mut |expr| {
        if let Some(member) = member_of_mut(expr)
            && let Some(name) = in_brackets(&member.prop)
        {
            member.prop = MemberProp::Ident(name);
        }
    });
}

/// `module` with those names after a dot; none when it has none in brackets.
pub(crate) fn dotted(module: &Module) -> Option<Module> {
    let mut finder = Finder(false);
    walk_module(&mut finder, module);
    finder.0.then(|| {
        let mut module = module.clone();
        after_dots(&mut module);
        module
    })
}
