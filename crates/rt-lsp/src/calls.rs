//! The calls of a module and the signatures they may use.

use rt_project::analysis::Analysis;
use rtc_swc::ast::{Callee, Expr, ExprOrSpread};
use rtc_syntax::walk::{self, Visit};
use rtc_types::intern::{Interner, Signature, Type, TypeId};
use rtc_types::ir::Callee as Resolved;

use crate::names::{Place, Unit};

/// A call or a `new` of a module.
#[derive(Clone, Copy, Debug)]
pub struct Call<'a> {
    /// All of it.
    pub place: Place,
    /// What is called.
    pub callee: &'a Expr,
    /// Whether it is a `new`.
    pub is_new: bool,
    /// Whether the checker made it from a method of the language core: its function takes the object before the rest.
    pub is_method: bool,
    /// What it is given.
    pub args: &'a [ExprOrSpread],
    /// The overload the checker chose, when what is called has several.
    pub overload: Option<usize>,
}

struct Calls<'a> {
    analysis: &'a Analysis,
    file: usize,
    found: Vec<Call<'a>>,
}

impl<'a> Visit<'a> for Calls<'a> {
    fn expr(&mut self, expr: &'a Expr) {
        let place = Place::of(0, expr);
        match expr {
            Expr::Call(call) => {
                if let Callee::Expr(callee) = &call.callee {
                    let overload = match self.analysis.checked.program.callee_of(self.file, call) {
                        Some(Resolved::Overload(at)) => Some(at),
                        _ => None,
                    };
                    // `list.map(f)` is `map(list, f)` after the checker: the object comes before the name.
                    let object = call.args.first().map(|arg| Place::of(0, arg.expr.as_ref()));
                    let is_method = object.is_some_and(|object| object.start < Place::of(0, callee.as_ref()).start);
                    let args = &call.args[usize::from(is_method)..];
                    self.found.push(Call { place, callee, is_new: false, is_method, args, overload });
                }
            }
            Expr::New(new) => {
                let args = new.args.as_deref().unwrap_or_default();
                self.found.push(Call {
                    place,
                    callee: &new.callee,
                    is_new: true,
                    is_method: false,
                    args,
                    overload: None,
                });
            }
            _ => {}
        }
        walk::walk_expr(self, expr);
    }
}

/// The calls of a module, each before those inside it.
#[must_use]
pub fn calls<'a>(analysis: &'a Analysis, unit: &Unit<'a>) -> Vec<Call<'a>> {
    let mut calls = Calls { analysis, file: unit.file, found: Vec::new() };
    walk::walk_module(&mut calls, unit.ast);
    calls.found
}

/// The call signatures of a type.
fn of_type(types: &Interner, ty: TypeId) -> Vec<Signature> {
    match types.get(ty) {
        Type::Object { calls, .. } => calls.clone(),
        Type::Instance { generic, .. } => match types.get(types.generic_body(*generic)) {
            Type::Object { calls, .. } => calls.clone(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The signatures of what a call calls.
#[must_use]
pub fn signatures(analysis: &Analysis, unit: &Unit<'_>, call: &Call<'_>) -> Vec<Signature> {
    let program = &analysis.checked.program;
    let Some(ty) = program.type_of(unit.file, call.callee) else { return Vec::new() };
    if call.is_new {
        let class = program.classes.iter().find(|class| class.value == ty);
        return class.map(|class| class.construct.clone()).into_iter().collect();
    }
    let mut found: Vec<Signature> =
        program.types.members(ty).into_iter().flat_map(|ty| of_type(&program.types, ty)).collect();
    if call.is_method {
        for signature in &mut found {
            signature.params.drain(..1);
        }
    }
    found
}
