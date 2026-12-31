//! The members of a promise that a value of type `unknown` holds. They are functions of the runtime, which no field has:
//! `typeof` says what they are, and a read of one without a call throws.

use rtc_analysis::compat::may_be_library;
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_types::intern::TypeId;

use crate::assign::written_name;
use crate::context::{FunctionCx, Lower};
use crate::dynamic::OF_EVERY_PROMISE;
use crate::exprs::bare;
use crate::operators::FUNCTION;

impl FunctionCx<'_, '_> {
    /// Whether `object`, of one of the types `receivers`, may be a promise whose member `name` has no place to read.
    fn may_be_promise_with(&self, object: &Type, receivers: &[TypeId], name: &str) -> bool {
        let types = &self.cx.shared.types.borrow();
        *object == Type::Ptr
            && OF_EVERY_PROMISE.contains(&name)
            && receivers.iter().any(|ty| may_be_library(types, *ty))
    }

    /// Throws when `object` is a promise and `name` one of its members, which is no value without a call.
    pub fn refuse_promise(&mut self, object: Value, receivers: &[TypeId], name: &str) -> Lower<()> {
        if !self.may_be_promise_with(&self.ty(object), receivers, name) {
            return Ok(());
        }
        let (promise, other) = (self.body.block(), self.body.block());
        let is_promise = self.is_promise(object)?;
        self.body.branch(is_promise, promise, other);
        self.body.go_to(promise);
        self.wrong_property(name);
        self.body.end(Op::Unreachable);
        self.body.go_to(other);
        Ok(())
    }

    /// What `typeof` gives for `expr` when it is a method of a value that may be a promise; none for any other.
    pub fn type_name_of_method(&mut self, expr: &Expr) -> Lower<Option<Value>> {
        let Expr::Member(member) = bare(expr) else { return Ok(None) };
        let Some(name) = written_name(&member.prop).filter(|name| !name.starts_with('[')) else { return Ok(None) };
        let receiver = self.checked(&member.obj)?;
        let held = self.cx.value_type(receiver, member.span)?;
        if !self.may_be_promise_with(&held, &[receiver], &name) {
            return Ok(None);
        }
        let object = self.expr(&member.obj)?;
        let (join, out) = self.join(Type::Str);
        let (promise, other) = (self.body.block(), self.body.block());
        let is_promise = self.is_promise(object)?;
        self.body.branch(is_promise, promise, other);
        self.body.go_to(promise);
        let function = self.string(FUNCTION);
        self.body.jump_with(join, function);
        self.body.go_to(other);
        let value = self.read_property(object, &[receiver], &name, member.span)?;
        let named = self.type_of(value)?;
        self.body.jump_with(join, named);
        self.body.go_to(join);
        Ok(Some(out))
    }
}
