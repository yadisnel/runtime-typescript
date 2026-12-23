//! Tuples shown as others (009 FR-001): a `[string, number]` goes where a `[unknown, unknown]` is asked for and is still
//! the same object, whose elements stay as they were made. `tuple_reads` makes the reads and the writes of such a type go
//! through the functions that this module adds. A value the tuple has no room for throws `ERR_BAD_CAST` (JD-081).

use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::common::Span;

use crate::array_views::may_show;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::functions::emit;
use crate::ssa::index;
use crate::tuple_reads::{SHOWS, read_of, write_of};

impl ModuleCx<'_> {
    /// The tuple type of `target` that a tuple of type `member` is shown as.
    pub fn tuple_in(&self, member: &Type, target: &Type) -> Option<Type> {
        let size = self.tuple_size(member)?;
        let takes = |shown: &Type| {
            (0..size).all(|at| {
                let kept = self.members(&self.field_of(shown, at));
                let made = self.members(&self.field_of(member, at));
                made.iter().all(|ty| kept.contains(ty) || (may_show(ty) && self.fits(ty, &self.field_of(shown, at))))
            })
        };
        self.members(target).into_iter().find(|ty| ty != member && self.tuple_size(ty) == Some(size) && takes(ty))
    }
}

impl FunctionCx<'_, '_> {
    /// The tuple `value` where one of type `target` is asked for.
    pub fn shown_tuple(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        let made = self.ty(value);
        let key = format!("{made} to {target}");
        if !self.cx.adapters.contains_key(&key) {
            let name = format!("{}{SHOWS}{}", self.cx.out.name, self.cx.adapters.len());
            self.cx.adapters.insert(key, name.clone());
            let shows = Signature { params: vec![made.clone()], ret: target.clone() };
            emit(self.cx, name.clone(), span, &shows, None, |f, params| {
                let tuple = f.cast(params[0], target);
                f.body.end(Op::Return(Some(tuple)));
                Ok(())
            })?;
            for at in 0..self.cx.tuple_size(&made).unwrap_or_default() {
                self.convert_position((&made, target), &name, at, span)?;
            }
        }
        Ok(self.cast(value, target))
    }

    /// Adds the functions that read and write the element at `at` of a tuple `made` as that of a tuple `shown`.
    fn convert_position(&mut self, (made, shown): (&Type, &Type), name: &str, at: usize, span: Span) -> Lower<()> {
        let (kept, seen) = (self.cx.field_of(made, at), self.cx.field_of(shown, at));
        let read = Signature { params: vec![made.clone()], ret: seen.clone() };
        emit(self.cx, read_of(name, at), span, &read, None, |f, params| {
            let element = f.load_field(params[0], index(at), kept.clone());
            let element = f.convert(element, &seen, span)?;
            f.body.end(Op::Return(Some(element)));
            Ok(())
        })?;
        let write = Signature { params: vec![made.clone(), seen.clone()], ret: Type::Void };
        emit(self.cx, write_of(name, at), span, &write, None, |f, params| {
            let element = f.fitted_back(params[1], &kept, span)?;
            f.store_field(params[0], index(at), element);
            f.body.end(Op::Return(None));
            Ok(())
        })
    }
}
