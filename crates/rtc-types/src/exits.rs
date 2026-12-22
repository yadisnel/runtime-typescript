//! The calls control never goes past (007 FR-003): those of a function whose written type says that it returns `never`.

use rtc_swc::ast::{Callee, Expr, MemberProp};

use crate::binder::{Checker, SymbolKind};
use crate::intern::well_known;

impl Checker {
    /// Whether a statement is a call that never returns. As in the official compiler, the type of each name of the
    /// callee has to be written: a function that is known to throw only by its body ends nothing.
    pub(crate) fn is_never_call(&self, statement: &Expr) -> bool {
        let Expr::Call(call) = statement else { return false };
        let Callee::Expr(callee) = &call.callee else { return false };
        self.ir.type_of(self.file, statement) == Some(well_known::NEVER) && self.has_written_type(callee)
    }

    /// Whether a callee is a name, or names joined by dots, whose types the program writes.
    fn has_written_type(&self, callee: &Expr) -> bool {
        match callee {
            Expr::This(_) => true,
            Expr::Ident(name) => self.lookup(&name.sym).is_none_or(|index| {
                let index = self.symbols[index].alias.unwrap_or(index);
                self.symbols[index].kind != SymbolKind::Let && !self.declared.widening_consts.contains(&index)
            }),
            Expr::Member(member) => matches!(member.prop, MemberProp::Ident(_)) && self.has_written_type(&member.obj),
            _ => false,
        }
    }
}
