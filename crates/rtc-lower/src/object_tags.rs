//! `Object.prototype.toString.call(value)`, the text that says what a value is: `[object Array]`, or `[object Tag]` with
//! the `[Symbol.toStringTag]` of an object.

use rtc_analysis::model::ClassId;
use rtc_ir::{BlockId, Type, Value};
use rtc_swc::ast::{CallExpr, Callee, Expr, MemberExpr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::TypeId;

use crate::assign::written_name;
use crate::class_env::ClassRef;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::exprs::bare;
use crate::integers::is_number;

/// The classes of the library whose objects have a tag without a `[Symbol.toStringTag]`, with their modules. The
/// declarations of the errors are in none.
const TAGGED: [(Option<&str>, &str, &str); 3] = [
    (Some("rt:lang/date.ts"), "Date", "[object Date]"),
    (Some("rt:lang/regexp.ts"), "RegExp", "[object RegExp]"),
    (None, "Error", "[object Error]"),
];

const PROMISE: &str = "[object Promise]";

/// The object of `expr` when it reads its member `name`.
fn object_of<'e>(expr: &'e Expr, name: &str) -> Option<&'e Expr> {
    let Expr::Member(MemberExpr { obj, prop, .. }) = bare(expr) else { return None };
    (written_name(prop).as_deref() == Some(name)).then(|| bare(obj))
}

impl ModuleCx<'_> {
    /// Whether `call` is one of `Object.prototype.toString.call`.
    fn asks_for_tag(&self, call: &CallExpr) -> bool {
        let Callee::Expr(callee) = &call.callee else { return false };
        let global = object_of(callee, "call")
            .and_then(|method| object_of(method, "toString"))
            .and_then(|prototype| object_of(prototype, "prototype"));
        global.is_some_and(|global| {
            matches!(global, Expr::Ident(name) if &*name.sym == "Object") && self.named(global).is_none()
        })
    }

    /// The class `name` of the module `module` of the library, or of the errors, when the program has it.
    fn library_class(&self, module: Option<&str>, name: &str) -> Option<ClassId> {
        let program = self.program();
        let is_it = |file: usize| match module {
            Some(module) => program.module(file).is_some_and(|found| found.name == module),
            None => program.declares_errors(file),
        };
        program.classes.iter().position(|class| class.name == name && is_it(class.file))
    }
}

impl FunctionCx<'_, '_> {
    /// What `call` gives when it asks for the tag of a value; none for any other call.
    pub fn object_tag(&mut self, call: &CallExpr) -> Lower<Option<Value>> {
        if !self.cx.asks_for_tag(call) {
            return Ok(None);
        }
        let Some(first) = call.args.first() else { return Ok(Some(self.string("[object Undefined]"))) };
        if call.args.iter().any(|arg| arg.spread.is_some()) {
            return self.fail(call.span, "a `...` in this call");
        }
        let of = self.checked(&first.expr)?;
        let types = self.cx.type_members(of);
        let value = self.expr(&first.expr)?;
        for other in &call.args[1..] {
            self.expr(&other.expr)?;
        }
        self.tag_of(value, &types, first.expr.span()).map(Some)
    }

    fn tag_of(&mut self, value: Value, types: &[TypeId], span: Span) -> Lower<Value> {
        let value = self.unheld(value, span)?;
        let ty = self.ty(value);
        let tag = match &ty {
            Type::Union(_) => {
                return self.per_member(value, &Type::Str, |f, inner, _| f.tag_of(inner, types, span).map(Some));
            }
            Type::Struct(shape) if self.is_tuple(*shape) => "[object Array]",
            Type::Struct(_) | Type::Ptr => return self.tag_of_object(value, types, span),
            Type::Array(_) => "[object Array]",
            Type::Closure(_) => "[object Function]",
            Type::Promise(_) => PROMISE,
            Type::Str => "[object String]",
            Type::I1 => "[object Boolean]",
            Type::BigInt => "[object BigInt]",
            Type::Symbol => "[object Symbol]",
            Type::Null => "[object Null]",
            Type::Undefined => "[object Undefined]",
            ty if is_number(ty) => "[object Number]",
            ty => return self.fail(span, format!("the tag of a value of type {ty}")),
        };
        Ok(self.string(tag))
    }

    fn tag_of_object(&mut self, object: Value, types: &[TypeId], span: Span) -> Lower<Value> {
        let of_object = |f: &mut Self| f.tagged_text(object, types, span, &|f| f.tag_of_class(object, span));
        if self.may_be_list(object, types) {
            return self.as_list_or(object, (&Type::Str, span), |f, _| Ok(f.string("[object Array]")), of_object);
        }
        of_object(self)
    }

    /// The tag of an object without one of its own.
    fn tag_of_class(&mut self, object: Value, span: Span) -> Lower<Value> {
        let object = self.cast(object, &Type::Ptr);
        let (join, out) = self.join(Type::Str);
        for (module, name, tag) in TAGGED {
            let Some(class) = self.cx.library_class(module, name) else { continue };
            let is_one = self.instance_of_class(object, ClassRef { class, environment: None }, span)?;
            self.tagged_when(is_one, tag, join);
        }
        let is_promise = self.is_promise(object)?;
        self.tagged_when(is_promise, PROMISE, join);
        let plain = self.string("[object Object]");
        self.body.jump_with(join, plain);
        self.body.go_to(join);
        Ok(out)
    }

    /// Goes to `join` with `tag` when `condition` holds.
    fn tagged_when(&mut self, condition: Value, tag: &str, join: BlockId) {
        let (yes, next) = (self.body.block(), self.body.block());
        self.body.branch(condition, yes, next);
        self.body.go_to(yes);
        let tag = self.string(tag);
        self.body.jump_with(join, tag);
        self.body.go_to(next);
    }
}
