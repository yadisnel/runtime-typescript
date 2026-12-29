//! Strings (009 FR-010): concatenation, template literals, units and code points.

use rtc_ir::inst::IntCond;
use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::ast::{BinExpr, BinaryOp, Expr, Lit, Tpl};
use rtc_swc::atoms::Wtf8Atom;
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::TypeId;

use crate::alloc::REGION_HEAP;
use crate::context::{FunctionCx, Lower};
use crate::exprs::bare;
use crate::primitives::Hint;
use crate::text::is_plain;

impl FunctionCx<'_, '_> {
    /// `left + right`, where one of them is a string.
    pub fn concat(&mut self, [left, right]: [Value; 2], types: [TypeId; 2], span: Span) -> Lower<Value> {
        let region = self.string_region(span)?;
        let left = self.text_by(left, (&types[..1], Hint::Either), region, span)?;
        let right = self.text_by(right, (&types[1..], Hint::Either), region, span)?;
        Ok(self.join_text(left, right, region))
    }

    /// The UTF-16 units of `text`, as an integer.
    pub fn text_length(&mut self, text: Value) -> Value {
        self.call_runtime("rt_string_length", vec![text])
    }

    /// `text[at]`: the string of a unit, and `undefined` when `at` is the index of none.
    pub fn read_unit(&mut self, text: Value, at: Value, span: Span) -> Lower<Value> {
        let length = self.text_length(text);
        self.read_within(length, at, &Type::Str, span, |f, at| {
            let region = f.int(Type::I8, REGION_HEAP);
            f.call_runtime("rt_string_char_at", vec![text, at, region])
        })
    }

    /// Runs `body` with the string of each code point of `text`. `next` is where the body goes on with the following
    /// one.
    pub fn each_symbol(
        &mut self,
        text: Value,
        body: impl FnOnce(&mut Self, Value, BlockId, BlockId) -> Lower<()>,
    ) -> Lower<()> {
        let offset = self.body.var(Type::I64);
        let start = self.int(Type::I64, 0);
        self.body.set(offset, start);
        let (head, inside, next, exit) = (self.body.block(), self.body.block(), self.body.block(), self.body.block());
        self.body.jump(head);
        self.body.go_to(head);
        let at = self.body.get(offset);
        let following = self.call_runtime("rt_string_next", vec![text, at]);
        let end = self.int(Type::I64, 0);
        let more = self.compare(IntCond::Sge, following, end);
        self.body.branch(more, inside, exit);
        self.body.go_to(inside);
        let region = self.int(Type::I8, REGION_HEAP);
        let symbol = self.call_runtime("rt_string_symbol", vec![text, at, region]);
        body(self, symbol, next, exit)?;
        self.body.jump(next);
        self.body.go_to(next);
        self.body.set(offset, following);
        self.body.jump(head);
        self.body.go_to(exit);
        Ok(())
    }

    /// The string of `left` and then `right`: a constant when both are (004 FR-015).
    pub fn join_text(&mut self, left: Value, right: Value, region: i64) -> Value {
        if let (Some(left), Some(right)) = (self.body.text_at(left), self.body.text_at(right)) {
            let joined = left.code_points().into_iter().chain(right.code_points()).collect();
            return self.body.emit(Op::Strconst(joined), Type::Str);
        }
        let region = self.int(Type::I8, region);
        self.call_runtime("rt_string_concat", vec![left, right, region])
    }

    /// A template literal: its texts and the text of its values, in order.
    pub fn template(&mut self, template: &Tpl) -> Lower<Value> {
        let region = if template.exprs.is_empty() { REGION_HEAP } else { self.string_region(template.span)? };
        // Whether the text of the value may be of another string, which lives where that one does.
        let mut is_shared = false;
        let mut out = None;
        let mut exprs = template.exprs.iter();
        for quasi in &template.quasis {
            // Only a tagged template can have a text without a value.
            let text = quasi.cooked.iter().flat_map(Wtf8Atom::code_points).collect::<Vec<_>>();
            if !text.is_empty() {
                let text = self.body.emit(Op::Strconst(text.into_iter().collect()), Type::Str);
                out = Some(self.after(out, text, region));
            }
            if let Some(expr) = exprs.next() {
                let value = self.expr(expr)?;
                let types = [self.checked(expr)?];
                is_shared = !is_plain(&self.ty(value)) || self.ty(value) == Type::Str;
                let text = self.text_of(value, &types, region, expr.span())?;
                out = Some(self.after(out, text, region));
            }
        }
        let out = out.unwrap_or_else(|| self.string(""));
        let pieces = template.quasis.iter().filter(|quasi| !quasi.raw.is_empty()).count() + template.exprs.len();
        if pieces > 1 || !is_shared {
            return Ok(out);
        }
        let nothing = self.string("");
        Ok(self.join_text(out, nothing, region))
    }

    fn after(&mut self, before: Option<Value>, text: Value, region: i64) -> Value {
        before.map_or(text, |before| self.join_text(before, text, region))
    }
}

/// The code points of a concatenation of literals (004 FR-015), read in one pass however many it joins.
pub(crate) fn joined_literals(expr: &Expr) -> Option<Vec<u32>> {
    let mut pieces = Vec::new();
    let mut rest = bare(expr);
    while let Expr::Bin(BinExpr { op: BinaryOp::Add, left, right, .. }) = rest {
        pieces.push(joined_literals(right)?);
        rest = bare(left);
    }
    pieces.push(match rest {
        Expr::Lit(Lit::Str(text)) => text.value.code_points().collect(),
        Expr::Tpl(Tpl { quasis, exprs, .. }) if exprs.is_empty() => {
            quasis.iter().filter_map(|quasi| quasi.cooked.as_ref()).flat_map(Wtf8Atom::code_points).collect()
        }
        _ => return None,
    });
    Some(pieces.into_iter().rev().flatten().collect())
}
