//! The strings that loops build (004 FR-016). While a loop that only appends to a variable runs, what it has built is in
//! a variable of its own: a string while it is short, and then an append buffer (`rt_string_build`). The variable of the
//! program takes the whole string on each way out of the loop, an error and a jump of an outer one included. Nothing in
//! the loop reads the variable, as 008 proved, so no string between two appends is seen.

use rtc_analysis::escape::Region;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::model::{Node, peel};
use rtc_ir::{Type, Value};
use rtc_swc::ast::{AssignExpr, AssignOp, AssignTarget, Expr, SimpleAssignTarget};
use rtc_swc::common::Span;
use rtc_types::ir::SymbolId;

use crate::alloc::{REGION_ARENA, REGION_HEAP};
use crate::body::Var;
use crate::context::{FunctionCx, Lower};
use crate::places::Place;
use crate::primitives::Hint;

/// A string being built: the variable, what holds the text and its region.
#[derive(Clone, Copy)]
struct Building {
    symbol: SymbolId,
    held: Var,
    region: i64,
}

impl FunctionCx<'_, '_> {
    /// Lowers `run`, the part of the loop at `span` that repeats, which builds the strings it only appends to.
    pub fn building(&mut self, span: Span, run: impl FnOnce(&mut Self) -> Lower<()>) -> Lower<()> {
        let strings = self.begin(span);
        if strings.is_empty() {
            return run(self);
        }
        let ended = self.body.block();
        let repeat = |f: &mut Self| {
            run(f)?;
            for string in &strings {
                f.buffers.remove(&string.symbol);
            }
            f.body.jump(ended);
            Ok(())
        };
        // Nothing in the function sees the variables after an error that it does not catch.
        let is_caught = self.body.handler.is_some();
        self.with_cleanup(repeat, |f, error| {
            if error.is_none() || is_caught {
                f.write_built(&strings);
            }
            Ok(())
        })?;
        self.body.go_to(ended);
        self.write_built(&strings);
        Ok(())
    }

    /// Starts the strings of the loop at `span`, each with the text its variable has.
    fn begin(&mut self, span: Span) -> Vec<Building> {
        let node = Node::new(self.cx.file, span);
        let found = self.cx.shared.analysis.buffers.get(&node).cloned().unwrap_or_default();
        let mut strings = Vec::new();
        for string in found {
            let Some(Place::Value(var)) = self.places.get(&string.variable).copied() else { continue };
            let allocations = &self.cx.shared.analysis.escape.allocations;
            let decisions = string.appends.iter().map(|text| allocations.get(&(*text, AllocationKind::String)));
            let is_heap = decisions.into_iter().any(|found| found.is_none_or(|found| found.region == Region::Heap));
            let region = if is_heap { REGION_HEAP } else { REGION_ARENA };
            let text = self.body.get(var);
            let text = self.cast(text, &Type::Ptr);
            let held = self.body.var(Type::Ptr);
            self.body.set(held, text);
            self.buffers.insert(string.variable, (held, region));
            strings.push(Building { symbol: string.variable, held, region });
        }
        strings
    }

    /// Gives each variable the string built.
    fn write_built(&mut self, strings: &[Building]) {
        for string in strings {
            let Some(Place::Value(var)) = self.places.get(&string.symbol).copied() else { continue };
            let region = self.int(Type::I8, string.region);
            let held = self.body.get(string.held);
            let text = self.call_runtime("rt_string_built", vec![held, region]);
            self.body.set(var, text);
        }
    }

    /// Lowers `expr`, a statement, when it appends to a string being built, and says whether it does.
    pub fn append_to_string(&mut self, expr: &Expr) -> Lower<bool> {
        let Expr::Assign(assign) = peel(expr) else { return Ok(false) };
        let AssignTarget::Simple(SimpleAssignTarget::Ident(target)) = &assign.left else { return Ok(false) };
        let building = self.cx.referred(&target.id).and_then(|symbol| self.buffers.get(&symbol).copied());
        let Some((held, region)) = building else { return Ok(false) };
        self.at(assign.span, |f| {
            // An error in any of them leaves the variable as it was.
            let texts = appended(assign).into_iter().map(|part| f.appended_text(part, region, assign.span));
            let texts = texts.collect::<Lower<Vec<Value>>>()?;
            for text in texts {
                let (before, to) = (f.body.get(held), f.int(Type::I8, region));
                let after = f.call_runtime("rt_string_build", vec![before, text, to]);
                f.body.set(held, after);
            }
            Ok(true)
        })
    }

    fn appended_text(&mut self, part: &Expr, region: i64, span: Span) -> Lower<Value> {
        let value = self.expr(part)?;
        let types = [self.checked(part)?];
        self.text_by(value, (&types, Hint::Either), region, span)
    }
}

/// What `assign`, an append of a statement, adds to the string, in order: `x` in `s += x`, and `a` and `b` in
/// `s = s + a + b`.
fn appended(assign: &AssignExpr) -> Vec<&Expr> {
    if assign.op != AssignOp::Assign {
        return vec![&assign.right];
    }
    let mut parts = Vec::new();
    let mut left = peel(&assign.right);
    while let Expr::Bin(binary) = left {
        parts.push(&*binary.right);
        left = peel(&binary.left);
    }
    parts.reverse();
    parts
}
