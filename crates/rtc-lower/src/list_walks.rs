//! `for…of` over what `values`, `keys` and `entries` of an array give: the loop over the array that their iterators do, with
//! none of their objects (029). Each step reads the length again, as they do.

use rtc_ir::{Type, Value};
use rtc_swc::ast::{Callee, Expr, ForHead, ForOfStmt, Pat};
use rtc_types::intern::{TypeId, well_known};

use crate::captures::names;
use crate::context::{FunctionCx, Lower};
use crate::destructure::Mode;
use crate::exprs::bare;

/// The module of the methods of the arrays.
const ARRAYS: &str = "rt:lang/array.ts";

/// What a loop takes of each element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Walked {
    Values,
    Keys,
    Entries,
}

/// The two parts that the pattern of a loop over `entries` names.
fn pair(head: &ForHead) -> Option<(&Pat, &[Option<Pat>], Mode)> {
    let (pat, mode): (&Pat, Mode) = match head {
        ForHead::VarDecl(vars) => (&vars.decls[0].name, Mode::Declare),
        ForHead::Pat(pat) => (pat, Mode::Assign),
        ForHead::UsingDecl(_) => return None,
    };
    let Pat::Array(array) = pat else { return None };
    let is_plain = array.elems.len() <= 2 && !array.elems.iter().flatten().any(|part| matches!(part, Pat::Rest(_)));
    is_plain.then_some((pat, array.elems.as_slice(), mode))
}

impl FunctionCx<'_, '_> {
    /// The array that the loop `stmt` goes over through one of its iterators, when nothing else sees the iterator.
    pub fn list_walk<'e>(&mut self, stmt: &'e ForOfStmt) -> Lower<Option<(&'e Expr, Walked)>> {
        let Expr::Call(call) = bare(&stmt.right) else { return Ok(None) };
        let (Callee::Expr(callee), [list]) = (&call.callee, call.args.as_slice()) else { return Ok(None) };
        let Some(symbol) = self.core_member(callee).filter(|_| list.spread.is_none() && !stmt.is_await) else {
            return Ok(None);
        };
        let program = self.cx.program();
        let declared = &program.symbols[symbol];
        if program.module(declared.file).is_none_or(|module| module.name != ARRAYS) {
            return Ok(None);
        }
        let walked = match &*declared.name {
            "values" => Walked::Values,
            "keys" => Walked::Keys,
            "entries" if pair(&stmt.left).is_some() => Walked::Entries,
            _ => return Ok(None),
        };
        let is_list = matches!(self.type_at(&list.expr)?, Type::Array(_));
        Ok(is_list.then_some((&*list.expr, walked)))
    }

    /// The loop `stmt` over the `entries` of `list`, an array of the checker's types `types`.
    pub fn each_pair(&mut self, labels: Vec<String>, stmt: &ForOfStmt, list: Value, types: &[TypeId]) -> Lower<()> {
        let (Some((pat, parts, mode)), Type::Array(element)) = (pair(&stmt.left), self.ty(list)) else {
            return self.fail(stmt.span, "the entries of this value");
        };
        self.each_index(list, 0, |f, at, next, exit| {
            let value = f.element(list, at, &element);
            f.read_at(value, (list, at));
            let of_element = f.cx.element_types(types, 0);
            if mode == Mode::Declare {
                // The names of each step are new variables, which the closures of that step keep.
                names(pat).into_iter().try_for_each(|ident| f.open(ident).map(|_| ()))?;
            }
            if let Some(Some(part)) = parts.first() {
                let number = f.whole_number(at);
                f.bind(part, number, &[well_known::NUMBER], mode)?;
            }
            if let Some(Some(part)) = parts.get(1) {
                f.bind(part, value, &of_element, mode)?;
            }
            f.loop_body(labels, &stmt.body, next, exit)
        })
    }
}
