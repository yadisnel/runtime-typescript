//! The values of type `any` of the library where the program gives them another type (JD-103). The conversions tell apart
//! the kinds of values, and every object is held in one way: a value that is an object is asked for its shape here, as
//! `value as T` asks an `unknown`, before anything reads it as a `T`.

use rtc_ir::{Signature, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{TypeId, well_known};
use rtc_types::ir::AnyTaken;

use crate::closures::Asks;
use crate::context::{FunctionCx, Lower};

impl FunctionCx<'_, '_> {
    /// `value`, the one of `expr`, as the type that it takes from `any`, once it is asked for its shape.
    pub fn any_taken(&mut self, value: Value, expr: &Expr) -> Lower<Value> {
        match self.cx.program().any_taken_at(self.cx.file, expr) {
            None => Ok(value),
            Some(AnyTaken::Value(ty)) => {
                let ty = self.cx.concrete(*ty);
                if !self.cx.is_unknown(&self.ty(value)) {
                    return Ok(value);
                }
                self.only_shape(value, ty, expr.span())?;
                let held = self.cx.value_type(ty, expr.span())?;
                self.convert(value, &held, expr.span())
            }
            Some(AnyTaken::Parameters(asked)) => self.asking(value, asked, expr.span()),
        }
    }

    /// The checker's type of the value that `any_taken` gives for `expr`.
    pub fn taken_type(&self, expr: &Expr) -> Lower<TypeId> {
        match self.cx.program().any_taken_at(self.cx.file, expr) {
            Some(AnyTaken::Value(ty)) => Ok(self.cx.concrete(*ty)),
            _ => self.checked(expr),
        }
    }

    /// Throws `ERR_BAD_CAST` when `value`, an `unknown`, holds an object that is no `ty`. The conversion to a `ty` checks
    /// the other kinds of values.
    pub fn only_shape(&mut self, value: Value, ty: TypeId, span: Span) -> Lower<()> {
        if self.body.is_dead() || !self.cx.is_unknown(&self.ty(value)) || !self.has_shapes(ty, span)? {
            return Ok(());
        }
        let (object, next) = (self.body.block(), self.body.block());
        let is_object = self.holds(value, |member| *member == Type::Ptr);
        self.body.branch(is_object, object, next);
        self.body.go_to(object);
        self.only_if_is(value, (well_known::UNKNOWN, ty), span)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// Whether some value of type `ty` is held as an object of any shape.
    fn has_shapes(&mut self, ty: TypeId, span: Span) -> Lower<bool> {
        let held = self.cx.value_type(ty, span)?;
        Ok(!self.cx.is_unknown(&held) && self.cx.members(&held).contains(&Type::Ptr))
    }

    /// The function `value`, given where one that takes `any` is, as one that asks what it gets for the parameters `asked`.
    fn asking(&mut self, value: Value, asked: &[(usize, TypeId)], span: Span) -> Lower<Value> {
        let Type::Closure(from) = self.ty(value) else { return Ok(value) };
        let first = usize::from(from.receiver);
        let unknown = self.cx.unknown();
        let mut to = Signature::clone(&from);
        let mut asks = Vec::new();
        for (at, ty) in asked {
            let ty = self.cx.concrete(*ty);
            let has_shapes = self.has_shapes(ty, span)?;
            let Some(param) = to.params.get_mut(first + at).filter(|_| has_shapes) else { continue };
            *param = unknown.clone();
            asks.push((*at, ty));
        }
        if asks.is_empty() {
            return Ok(value);
        }
        self.adapted_asking((value, None), (&from, &to), Asks { params: &asks, truth: false }, span)
    }
}
