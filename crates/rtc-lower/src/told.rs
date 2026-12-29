//! The names and the properties that the program gives to its type guards. The checker narrows them after a call that
//! returns `true` and after one that returns `false`, and only the guard knows whether it is right (048 FR-007).

use std::collections::HashSet;

use rtc_analysis::model::Model;
use rtc_analysis::validated::guard_of;
use rtc_swc::ast::Expr;
use rtc_types::intern::PredicateTarget;
use rtc_types::ir::SymbolId;

use crate::assign::written_name;
use crate::context::named;
use crate::exprs::bare;

/// What a type guard is asked about anywhere in the program.
#[derive(Default)]
pub(crate) struct Told {
    names: HashSet<SymbolId>,
    /// The names of the properties, of any object.
    properties: HashSet<String>,
}

impl Told {
    /// Those of the program of `model`.
    pub fn of(model: &Model<'_>) -> Self {
        let mut told = Self::default();
        for call in model.uses.iter().flat_map(|uses| &uses.calls) {
            let Some(callee) = call.callee() else { continue };
            let ty = model.program.type_of(call.node.file, callee);
            let Some((predicate, _)) = ty.and_then(|ty| guard_of(&model.program.types, ty)) else { continue };
            let asked = match (predicate.target, bare(callee)) {
                (PredicateTarget::Param(at), _) => call.arguments().get(at).copied(),
                (PredicateTarget::This, Expr::Member(member)) => Some(&*member.obj),
                _ => None,
            };
            if let Some(asked) = asked {
                told.add(model, call.node.file, bare(asked));
            }
        }
        told
    }

    fn add(&mut self, model: &Model<'_>, file: usize, place: &Expr) {
        if let Some(symbol) = named(model.program, file, place) {
            self.names.insert(symbol);
        } else if let Expr::Member(member) = place {
            self.properties.extend(written_name(&member.prop));
        }
    }

    /// Whether `place`, an expression of `file`, may be one of them.
    pub fn has(&self, model: &Model<'_>, file: usize, place: &Expr) -> bool {
        let place = bare(place);
        match (named(model.program, file, place), place) {
            (Some(symbol), _) => self.names.contains(&symbol),
            (None, Expr::Member(member)) => {
                written_name(&member.prop).is_some_and(|name| self.properties.contains(&*name))
            }
            _ => false,
        }
    }
}
