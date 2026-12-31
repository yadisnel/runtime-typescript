//! Arrays shown as others: a `number[]` goes where a `(string | number)[]` is asked for and is still the same
//! array, whose elements stay as they were made. `array_reads` makes the reads and the writes of such a type go through the
//! functions that this module adds. A value the array has no room for throws `ERR_BAD_CAST` (JD-035).

use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::common::Span;

use crate::array_reads::{ADDS, READS, WRITES};
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::functions::emit;
use crate::integers::is_number;

/// Whether an array with elements of type `element` may be one of a narrower element.
pub(crate) fn may_show(element: &Type) -> bool {
    matches!(
        element,
        Type::Union(_) | Type::Ptr | Type::Array(_) | Type::Closure(_) | Type::Promise(_) | Type::Struct(_)
    )
}

impl ModuleCx<'_> {
    /// The array type of `target` that an array of type `member` is shown as. The one of a literal `[]` without a type, an
    /// array of `undefined` that has no element, is shown as any other.
    pub fn array_in(&self, member: &Type, target: &Type) -> Option<Type> {
        let Type::Array(made) = member else { return None };
        let made = self.members(made);
        let takes = |shown: &Type| {
            let kept = self.members(shown);
            made.iter().all(|ty| kept.contains(ty) || (may_show(ty) && self.fits(ty, shown)))
        };
        let members = self.members(target);
        let shown = members.iter().find(|ty| matches!(ty, Type::Array(shown) if takes(shown)));
        let any = || members.iter().find(|ty| made == [Type::Undefined] && matches!(ty, Type::Array(_)));
        shown.or_else(any).cloned()
    }

    /// The array type of `target` that an array of type `member` with wider elements is shown as: a list that began empty
    /// is read with the elements it had there. The read of one of another type throws (JD-147).
    pub fn narrower_array_in(&self, member: &Type, target: &Type) -> Option<Type> {
        let Type::Array(made) = member else { return None };
        let made = self.members(made);
        let mut members = self.members(target).into_iter();
        members.find(|ty| matches!(ty, Type::Array(shown) if made.iter().any(|ty| self.fits(ty, shown))))
    }
}

impl FunctionCx<'_, '_> {
    /// The array `value` where one of type `target` is asked for.
    pub fn shown_array(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        let made = self.ty(value);
        let key = format!("{made} to {target}");
        if let (Type::Array(kept), Type::Array(shown)) = (&made, target)
            && !self.cx.adapters.contains_key(&key)
        {
            let number = self.cx.adapters.len();
            let named = |mark: &str, module: &str| format!("{module}{mark}{number}");
            let module = self.cx.out.name.clone();
            self.cx.adapters.insert(key, named(READS, &module));
            let (kept, shown) = ((**kept).clone(), (**shown).clone());
            let read = Signature::new(vec![made.clone(), Type::I64], shown.clone());
            emit(self.cx, named(READS, &module), span, &read, None, |f, params| {
                let element = f.element(params[0], params[1], &kept);
                let is_empty = kept == Type::Undefined && !f.cx.fits(&kept, &shown);
                let element = if is_empty {
                    f.unforeseen_value(&shown)
                } else if f.cx.is_unknown(&shown) {
                    f.as_unknown(element, span)?
                } else {
                    f.convert(element, &shown, span)?
                };
                f.body.end(Op::Return(Some(element)));
                Ok(())
            })?;
            let write = Signature::new(vec![made.clone(), Type::I64, shown.clone()], Type::Void);
            emit(self.cx, named(WRITES, &module), span, &write, None, |f, params| {
                let element = f.fitted_back(params[2], &kept, span)?;
                f.store_element(params[0], params[1], element);
                f.body.end(Op::Return(None));
                Ok(())
            })?;
            let add = Signature::new(vec![made.clone(), shown], Type::Void);
            emit(self.cx, named(ADDS, &module), span, &add, None, |f, params| {
                let element = f.fitted_back(params[1], &kept, span)?;
                f.push(params[0], element);
                f.body.end(Op::Return(None));
                Ok(())
            })?;
        }
        Ok(self.cast(value, target))
    }

    /// `value` as the `kept` it was before it was shown as another type; throws when it is none.
    pub fn fitted_back(&mut self, value: Value, kept: &Type, span: Span) -> Lower<Value> {
        let from = self.ty(value);
        if let Type::Union(_) = from {
            return self.per_member(value, kept, |f, inner, _| f.member_back(inner, kept, span).map(Some));
        }
        self.member_back(value, kept, span)
    }

    /// The same for a value that is held in one way.
    pub fn member_back(&mut self, value: Value, kept: &Type, span: Span) -> Lower<Value> {
        let from = self.ty(value);
        let members = self.cx.members(kept);
        if members.contains(&from) {
            return self.convert(value, kept, span);
        }
        if is_number(&from) && members.iter().any(is_number) {
            return self.number_back(value, kept, span);
        }
        if self.cx.is_view(&from) {
            let whole = self.seen_through(value);
            return self.fitted_back(whole, kept, span);
        }
        if matches!(from, Type::Closure(_)) && self.cx.fits(&from, kept) {
            return self.convert(value, kept, span);
        }
        let (join, out) = self.join(kept.clone());
        if let (Type::Promise(_), Some(Type::Promise(made))) = (&from, self.cx.promise_in(kept)) {
            let (same, next) = (self.body.block(), self.body.block());
            let made = Op::PromiseOf { promise: value, value: Some(self.cx.identity(&made)) };
            let is_same = self.body.emit(made, Type::I1);
            self.body.branch(is_same, same, next);
            self.body.go_to(same);
            let promise = self.cx.promise_in(kept).unwrap_or_else(|| kept.clone());
            let held = self.cast(value, &promise);
            let held = self.convert(held, kept, span)?;
            self.body.jump_with(join, held);
            self.body.go_to(next);
        }
        if matches!(from, Type::Ptr) || self.cx.is_list(&from) {
            let object = self.cast(value, &Type::Ptr);
            for list in &members {
                let (same, next) = (self.body.block(), self.body.block());
                let is_same = match list {
                    Type::Struct(shape) => Op::InstanceOf { value: object, shape: *shape },
                    Type::Array(element) => Op::ArrayOf { object, element: self.cx.identity(element) },
                    _ => continue,
                };
                let is_same = self.body.emit(is_same, Type::I1);
                self.body.branch(is_same, same, next);
                self.body.go_to(same);
                let held = self.cast(object, list);
                let held = self.convert(held, kept, span)?;
                self.body.jump_with(join, held);
                self.body.go_to(next);
            }
        }
        self.never_fits(kept);
        self.body.go_to(join);
        Ok(out)
    }
}
