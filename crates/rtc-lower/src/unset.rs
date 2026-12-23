//! The variables declared without a value, as `let text: string;`. The checker refuses a read before the first
//! assignment in the code around the declaration, and it cannot tell when a function runs. So those that a function may
//! read, and all the ones of a module, record whether they have a value, and a read without one throws `ERR_TDZ`
//! (009 FR-008, FR-015, JD-066).

use std::collections::HashMap;

use rtc_swc::ast::{Decl, Stmt, VarDecl, VarDeclOrExpr};
use rtc_types::intern::Type as Checked;
use rtc_types::ir::{ModuleIr, Program, SymbolId};
use rtc_types::walk::{Visit, walk_decl, walk_module, walk_stmt};

use crate::captures::names;
use crate::modules::Symbols;

/// The variables without a value, each with whether it is written `let x!: T`, which no check of the checker covers.
pub(crate) type Unset = HashMap<SymbolId, bool>;

/// The variables of `module` declared without a value whose type has no `undefined`.
pub(crate) fn unset(program: &Program, module: &ModuleIr, symbols: &Symbols) -> Unset {
    let mut walk = Walk { program, file: module.file, symbols, found: Unset::new() };
    walk_module(&mut walk, &module.ast);
    walk.found
}

struct Walk<'p> {
    program: &'p Program,
    file: usize,
    symbols: &'p Symbols,
    found: Unset,
}

impl Walk<'_> {
    fn variables(&mut self, vars: &VarDecl) {
        for declarator in vars.decls.iter().filter(|d| d.init.is_none() && !vars.declare) {
            let symbols = names(&declarator.name).into_iter().filter_map(|n| self.symbols.get(&(self.file, n.span)));
            let without = symbols.filter(|symbol| !self.starts_undefined(**symbol));
            self.found.extend(without.map(|symbol| (*symbol, declarator.definite)).collect::<Vec<_>>());
        }
    }

    /// Whether `undefined`, what the variable has at first, is a value of its type.
    fn starts_undefined(&self, symbol: SymbolId) -> bool {
        let types = &self.program.types;
        let members = types.members(self.program.symbols[symbol].ty);
        members.iter().any(|ty| matches!(types.get(*ty), Checked::Undefined | Checked::Void | Checked::Unknown))
    }
}

impl<'a> Visit<'a> for Walk<'_> {
    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::Var(vars) = decl {
            self.variables(vars);
        }
        walk_decl(self, decl);
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::For(stmt) = stmt
            && let Some(VarDeclOrExpr::VarDecl(vars)) = &stmt.init
        {
            self.variables(vars);
        }
        walk_stmt(self, stmt);
    }
}
