//! Tagged templates: the call of a tag with the texts of the template and its values.
//!
//! The texts are an array that the expression makes the first time it runs, frozen, and gives again every other time. The
//! array of the texts as written, its `raw`, is in the buffer of the first one, after its last element. It is held there
//! as a string: an array seen as one of another element would have its accesses go through the views of the program.

use rtc_analysis::escape::Region;
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{Expr, ExprOrSpread, TaggedTpl, Tpl};
use rtc_types::intern::{Type as Checked, TypeId, well_known};

use crate::calls::Arguments;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::exprs::bare;
use crate::ssa::index;

impl ModuleCx<'_> {
    /// `id`, or the array of strings that a value of the type `TemplateStringsArray` is.
    pub fn stored_texts(&self, id: TypeId) -> TypeId {
        if self.program().template_texts != Some(id) {
            return id;
        }
        self.shared.types.borrow_mut().intern(Checked::Array { element: well_known::STRING, readonly: true })
    }
}

impl FunctionCx<'_, '_> {
    pub fn tagged_template(&mut self, expr: &Expr, tagged: &TaggedTpl) -> Lower<Value> {
        let tag = bare(&tagged.tag);
        let texts = self.texts(tag, &tagged.tpl)?;
        let argument = |expr| ExprOrSpread { spread: None, expr };
        let args: Vec<ExprOrSpread> = tagged.tpl.exprs.iter().cloned().map(argument).collect();
        self.call_with(expr, tag, &Arguments { args: &args, span: tagged.span, by_native: false, texts: Some(texts) })
    }

    /// The array of the texts of `template`, which goes to `tag`: the same one each time.
    fn texts(&mut self, tag: &Expr, template: &Tpl) -> Lower<Value> {
        let array = Type::array(Type::Str);
        let file = self.cx.program().module(self.cx.file).map_or("", |m| m.name.as_str());
        let name = format!("{file}#@texts.{}", template.span.lo.0);
        let ready = self.cx.global(format!("{name}.ready"), Type::I1, false);
        let global = self.cx.global(name, array.clone(), false);
        let (join, out) = self.join(array.clone());
        let (first, again) = (self.body.block(), self.body.block());
        let is_made = self.body.emit(Op::LoadGlobal(ready), Type::I1);
        self.body.branch(is_made, again, first);
        self.body.go_to(again);
        let known = self.body.emit(Op::LoadGlobal(global), array);
        self.body.jump_with(join, known);
        self.body.go_to(first);
        let made = self.new_texts(template)?;
        self.keep_automaton(tag, template);
        self.body.effect(Op::StoreGlobal { global, value: made });
        let done = self.int(Type::I1, 1);
        self.body.effect(Op::StoreGlobal { global: ready, value: done });
        self.body.jump_with(join, made);
        self.body.go_to(join);
        Ok(out)
    }

    fn new_texts(&mut self, template: &Tpl) -> Lower<Value> {
        let mut cooked = Vec::new();
        for quasi in &template.quasis {
            let Some(text) = &quasi.cooked else {
                return self.fail(quasi.span, "a text with an escape that is no character");
            };
            cooked.push(self.body.emit(Op::Strconst(text.code_points().collect()), Type::Str));
        }
        let mut raw = Vec::new();
        for quasi in &template.quasis {
            raw.push(self.string(&rtc_types::written_text(&quasi.raw)));
        }
        let raw = self.list_of(&raw);
        self.freeze(raw);
        let texts = self.list_of(&cooked);
        let object = self.cast(raw, &Type::Ptr);
        let held = self.cast(object, &Type::Str);
        self.push(texts, held);
        let length = self.int(Type::I64, i64::from(index(template.quasis.len())));
        self.body.effect(Op::ArrayTruncate { array: texts, length });
        self.freeze(texts);
        Ok(texts)
    }

    /// An array of the heap with these strings, and room for one more: the array of the texts as written.
    pub fn list_of(&mut self, texts: &[Value]) -> Value {
        let capacity = self.int(Type::I64, i64::from(index(texts.len() + 1)));
        let list = self.new_array(&Type::Str, capacity, Region::Heap);
        for text in texts {
            self.push(list, *text);
        }
        list
    }

    fn freeze(&mut self, list: Value) {
        let object = self.cast(list, &Type::Ptr);
        self.call_runtime("rt_object_freeze", vec![object]);
    }

    /// The texts as written of the array `texts`.
    pub fn raw_texts(&mut self, texts: Value) -> Value {
        let length = self.length(texts);
        let held = self.element(texts, length, &Type::Str);
        let raw = self.cast(held, &Type::Ptr);
        self.cast(raw, &Type::array(Type::Str))
    }
}
