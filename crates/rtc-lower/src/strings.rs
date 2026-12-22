//! Strings (009 FR-010): concatenation, the conversion of the other primitives, and template literals.

use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Tpl;
use rtc_swc::atoms::Wtf8Atom;
use rtc_swc::common::{Span, Spanned};

use crate::context::{FunctionCx, Lower};
use crate::runtime::REGION_HEAP;

/// The radix numbers are written in.
const DECIMAL: i64 = 10;

impl FunctionCx<'_, '_> {
    /// `left + right`, where one of them is a string.
    pub fn concat(&mut self, left: Value, right: Value, span: Span) -> Lower<Value> {
        let left = self.text_of(left, span)?;
        let right = self.text_of(right, span)?;
        Ok(self.join_text(left, right))
    }

    fn join_text(&mut self, left: Value, right: Value) -> Value {
        let region = self.int(Type::I8, REGION_HEAP);
        self.call_runtime("rt_string_concat", vec![left, right, region])
    }

    /// The `ToString` of ECMAScript.
    fn text_of(&mut self, value: Value, span: Span) -> Lower<Value> {
        match self.ty(value) {
            Type::Str => Ok(value),
            Type::F64 => {
                let (radix, region) = (self.int(Type::I32, DECIMAL), self.int(Type::I8, REGION_HEAP));
                Ok(self.call_runtime("rt_number_to_string", vec![value, radix, region]))
            }
            Type::I1 => {
                let (join, out) = self.join(Type::Str);
                let (yes, no) = (self.body.block(), self.body.block());
                self.body.branch(value, yes, no);
                for (block, text) in [(yes, "true"), (no, "false")] {
                    self.body.go_to(block);
                    let text = self.string(text);
                    self.body.jump_with(join, text);
                }
                self.body.go_to(join);
                Ok(out)
            }
            Type::Null => Ok(self.string("null")),
            Type::Undefined => Ok(self.string("undefined")),
            Type::Union(_) => self.per_member(value, &Type::Str, |f, inner, _| f.text_of(inner, span).map(Some)),
            ty => self.fail(span, format!("the text of a value of type {ty}")),
        }
    }

    /// A template literal: its texts and the text of its values, in order.
    pub fn template(&mut self, template: &Tpl) -> Lower<Value> {
        let mut out = None;
        let mut exprs = template.exprs.iter();
        for quasi in &template.quasis {
            // Only a tagged template can have a text without a value.
            let text = quasi.cooked.iter().flat_map(Wtf8Atom::code_points).collect::<Vec<_>>();
            if !text.is_empty() {
                let text = self.body.emit(Op::Strconst(text.into_iter().collect()), Type::Str);
                out = Some(self.after(out, text));
            }
            if let Some(expr) = exprs.next() {
                let value = self.expr(expr)?;
                let text = self.text_of(value, expr.span())?;
                out = Some(self.after(out, text));
            }
        }
        Ok(out.unwrap_or_else(|| self.string("")))
    }

    fn after(&mut self, before: Option<Value>, text: Value) -> Value {
        before.map_or(text, |before| self.join_text(before, text))
    }
}
