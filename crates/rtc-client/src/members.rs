//! The members of a namespace of `std/` that the patterns of a statement take: some of them have code only for the
//! server.

use rtc_swc::ast::{Decl, Expr, ObjectPatProp, Pat, PropName, Stmt};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{Visit, walk_decl};

use crate::names::binding;

/// The members that the patterns of `stmt` take of the namespace whose variable is `number`, each with its place.
pub(crate) fn read(stmt: &Stmt, number: u32) -> Vec<(String, Span)> {
    let mut members = Members { number, found: Vec::new() };
    members.stmt(stmt);
    members.found
}

struct Members {
    number: u32,
    found: Vec<(String, Span)>,
}

impl Members {
    fn is_namespace(&self, expr: &Expr) -> bool {
        matches!(expr, Expr::Ident(name) if binding(name) == self.number)
    }
}

impl<'a> Visit<'a> for Members {
    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::Var(var) = decl {
            for declarator in &var.decls {
                let (Pat::Object(pattern), Some(value)) = (&declarator.name, &declarator.init) else { continue };
                if self.is_namespace(value) {
                    self.found.extend(pattern.props.iter().filter_map(taken));
                }
            }
        }
        walk_decl(self, decl);
    }
}

/// The name of what a part of a pattern takes.
fn taken(prop: &ObjectPatProp) -> Option<(String, Span)> {
    match prop {
        ObjectPatProp::Assign(assign) => Some((assign.key.sym.to_string(), assign.key.span)),
        ObjectPatProp::KeyValue(pair) => match &pair.key {
            PropName::Ident(name) => Some((name.sym.to_string(), name.span())),
            _ => None,
        },
        ObjectPatProp::Rest(_) => None,
    }
}
