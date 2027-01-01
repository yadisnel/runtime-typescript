//! The generic functions of the global scope read as values where nothing gives their type arguments, as in
//! `const show: (value: number) => string = String` and `const isList = Array.isArray`.

use std::collections::HashSet;

use rtc_swc::ast::{Expr, Ident, MemberExpr, MemberProp, Module, Prop, PropOrSpread};
use rtc_swc::common::Span;
use rtc_syntax::walk_mut::change_expressions;

use crate::intern::{Signature, TypeId, well_known};
use crate::lang::{Calls, GLOBAL, known_global};

/// The names that are the object of a member, as in `Number.EPSILON`, or an operand, as in `value instanceof String`:
/// what they name there is the global itself.
#[derive(Default)]
struct Globals(HashSet<Span>);

impl Globals {
    fn add(&mut self, expr: &Expr) {
        if let Expr::Ident(name) = expr {
            self.0.insert(name.span);
        }
    }

    /// Adds what `expr` names so, if it is a member or an operation.
    fn add_parts(&mut self, expr: &Expr) {
        match expr {
            Expr::Member(member) => self.add(&member.obj),
            Expr::Bin(binary) => {
                self.add(&binary.left);
                self.add(&binary.right);
            }
            _ => {}
        }
    }
}

impl Calls<'_> {
    /// Gives their type arguments to the generic functions of the global scope that `module` reads as values.
    pub(crate) fn instantiate_read(&mut self, module: &mut Module) {
        change_expressions(module, &mut |expr| self.instantiate_member(expr));
        let mut globals = Globals::default();
        change_expressions(module, &mut |expr| globals.add_parts(expr));
        change_expressions(module, &mut |expr| match expr {
            Expr::Ident(name) if !globals.0.contains(&name.span) => {
                self.instantiate_for_any(GLOBAL, name);
            }
            Expr::Object(object) => {
                for prop in &object.props {
                    if let PropOrSpread::Prop(prop) = prop
                        && let Prop::Shorthand(name) = &**prop
                    {
                        self.instantiate_for_any(GLOBAL, name);
                    }
                }
            }
            _ => {}
        });
    }

    /// Makes `expr`, a member of a global read as a value, as `Array.isArray`, the function of that member.
    fn instantiate_member(&mut self, expr: &mut Expr) {
        let Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) = &*expr else { return };
        let Some(global) = self.global(obj).and_then(known_global) else { return };
        // `read_member` gives the one for values, and the other functions of the name take what this one leaves out.
        if self.members.of_global.contains_key(&(global, format!("{}$2", name.sym))) {
            return;
        }
        let name = Ident::from(name.clone());
        if self.instantiate_for_any(global, &name).is_some() {
            *expr = Expr::Ident(name);
        }
    }

    /// Gives `name`, a generic function of `global` whose result does not depend on its type parameters, as `String`,
    /// `unknown` for each one.
    fn instantiate_for_any(&mut self, global: &'static str, name: &Ident) -> Option<()> {
        if self.program.symbol_of(self.file, name).is_some() {
            return None;
        }
        let ty = self.members.of_global.get(&(global, name.sym.to_string())).map(|found| found.ty)?;
        let signature = self.signature(ty)?;
        let map: Vec<(u32, TypeId)> = signature.type_params.iter().map(|param| (*param, well_known::UNKNOWN)).collect();
        if self.program.types.substitute(signature.ret, &map) != signature.ret {
            return None;
        }
        let expected = Signature { type_params: Vec::new(), predicate: None, ..signature };
        let expected = self.program.types.substitute_signature(&expected, &map);
        self.instantiate_value((global, name), &expected)
    }
}
