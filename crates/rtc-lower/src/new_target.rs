//! `new.target` in a constructor (003 `contracts/strict-rules.md`): the class of the object under construction, which the
//! object says since before its constructor runs.

use rtc_analysis::model::ClassId;
use rtc_ir::{Type, Value};
use rtc_swc::ast::{Expr, MetaPropKind};
use rtc_swc::common::Span;

use crate::class_env::ClassRef;
use crate::context::{FunctionCx, Lower};
use crate::exprs::bare;
use crate::function_members::arity;

/// Whether `expr` is `new.target`.
pub(crate) fn is_new_target(expr: &Expr) -> bool {
    matches!(bare(expr), Expr::MetaProp(meta) if meta.kind == MetaPropKind::NewTarget)
}

impl FunctionCx<'_, '_> {
    /// The object under construction.
    pub fn constructed_here(&mut self, span: Span) -> Lower<Value> {
        let Some(this) = self.this_object() else { return self.fail(span, "`new.target` here") };
        Ok(self.cast(this, &Type::Ptr))
    }

    /// The `name` of `new.target`, or its `length`: that of the class of the object, looked for from the classes with
    /// the most superclasses to the one of the constructor.
    pub fn new_target_constant(&mut self, asked: &str, span: Span) -> Lower<Value> {
        let Some(home) = self.scope.map(|scope| scope.home) else { return self.fail(span, "`new.target` here") };
        let model = self.cx.shared.model;
        let mut classes: Vec<(usize, ClassId)> = (0..model.classes.len())
            .filter(|class| *class != home && model.ancestry(*class).contains(&home))
            .map(|class| (model.ancestry(class).len(), class))
            .collect();
        classes.sort_unstable_by(|a, b| b.cmp(a));
        if classes.iter().any(|(_, class)| self.cx.has_static(*class, asked)) || self.cx.has_static(home, asked) {
            return self.fail(span, format!("the static member `{asked}` of `new.target`"));
        }
        let object = self.constructed_here(span)?;
        let (join, out) = self.join(if asked == "name" { Type::Str } else { Type::F64 });
        for (_, class) in classes {
            let held = self.instance_of_class(object, ClassRef { class, environment: None }, span)?;
            let (yes, next) = (self.body.block(), self.body.block());
            self.body.branch(held, yes, next);
            self.body.go_to(yes);
            let value = self.class_constant(class, asked, span)?;
            self.body.jump_with(join, value);
            self.body.go_to(next);
        }
        let own = self.class_constant(home, asked, span)?;
        self.body.jump_with(join, own);
        self.body.go_to(join);
        Ok(out)
    }

    fn class_constant(&mut self, class: ClassId, asked: &str, span: Span) -> Lower<Value> {
        let model = self.cx.shared.model;
        let Some(info) = model.classes[class].as_ref() else { return self.fail(span, "a class without code") };
        if asked == "name" {
            return Ok(self.string(&info.name));
        }
        Ok(self.number(f64::from(arity(&model.functions[info.constructor].params))))
    }
}
