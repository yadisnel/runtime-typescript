//! The arguments of a function that is called through a type whose rest parameter is not at the same place as its own, or
//! where only one of the two has it (009 FR-020).

use rtc_analysis::escape::Region;
use rtc_ir::inst::{BinaryOp, IntCond};
use rtc_ir::{Signature, Type, Value};
use rtc_swc::common::Span;

use crate::calls::Arguments;
use crate::context::{FunctionCx, Lower};
use crate::ssa::index;

impl FunctionCx<'_, '_> {
    /// The arguments of the call of a closure held with the signature `held`. The one that the checker chose for a union of
    /// functions may have its rest parameter at another place: they are made as it says and then moved.
    pub fn args_of_closure(&mut self, arguments: &Arguments<'_>, held: &Signature) -> Lower<Vec<Value>> {
        let span = arguments.span;
        let joined = self.cx.program().union_signature(self.cx.file, span);
        let is_apart = |ty: &rtc_types::intern::TypeId| {
            let plain = self.cx.parameter_types(*ty).len() - usize::from(self.cx.has_rest(*ty));
            self.cx.has_rest(*ty) != held.rest || (held.rest && plain != held.plain())
        };
        let Some(joined) = joined.filter(is_apart) else { return self.args(arguments, held.rest, &held.params) };
        let chosen = self.cx.signature_of(joined, span)?;
        let values = self.args(arguments, chosen.rest, &chosen.params)?;
        let values = self.rearranged(&values, (&chosen, held), span)?;
        self.passed(&values, &held.params, span)
    }

    /// `values`, the arguments of a call through `given`, one for each parameter of `own` or for as many as there are.
    pub fn rearranged(
        &mut self,
        values: &[Value],
        (given, own): (&Signature, &Signature),
        span: Span,
    ) -> Lower<Vec<Value>> {
        if given.rest == own.rest && (!own.rest || given.plain() == own.plain()) {
            return Ok(values.to_vec());
        }
        let (first, list) = values.split_at(given.plain());
        let mut out: Vec<Value> = first.iter().copied().take(own.plain()).collect();
        for place in out.len()..own.plain() {
            let value = match list {
                [list] => self.element_or_none(*list, index(place - first.len()), span)?,
                _ => self.undefined(),
            };
            out.push(value);
        }
        if let Some(Type::Array(element)) = own.params.get(own.plain()) {
            out.push(self.gathered((first, list), own.plain(), element, span)?);
        }
        Ok(out)
    }

    /// `values`, the arguments of a call, for a function with the parameters of `own`; the last one is the array of a rest
    /// parameter when `rest` says so.
    pub fn placed(&mut self, (values, rest): (&[Value], bool), own: &Signature, span: Span) -> Lower<Vec<Value>> {
        let given = values.iter().map(|value| self.ty(*value)).collect();
        self.rearranged(values, (&Signature::new(given, Type::Void).with_rest(rest), own), span)
    }

    /// The element of `list` at the place `at`, or `undefined` when it has fewer.
    fn element_or_none(&mut self, list: Value, at: u32, span: Span) -> Lower<Value> {
        let Type::Array(element) = self.ty(list) else { return self.fail(span, "this type of a rest parameter") };
        let ty = self.cx.union(&[(*element).clone(), Type::Undefined]);
        let (at, length) = (self.int(Type::I64, i64::from(at)), self.length(list));
        let is_there = self.compare(IntCond::Slt, at, length);
        let (there, missing) = (self.body.block(), self.body.block());
        let (join, out) = self.join(ty.clone());
        self.body.branch(is_there, there, missing);
        self.body.go_to(there);
        let value = self.element(list, at, &element);
        let value = self.convert(value, &ty, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(missing);
        let value = self.undefined();
        let value = self.convert(value, &ty, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    /// The array, of `element`, of a rest parameter at the place `from`: the arguments of `first` from there on and
    /// those of `list`, the array of the rest parameter of the call if it has one. The last ones of `first` that are
    /// `undefined` are not in it, since nothing tells them from none (JD-050).
    fn gathered(
        &mut self,
        (first, list): (&[Value], &[Value]),
        from: usize,
        element: &Type,
        span: Span,
    ) -> Lower<Value> {
        let none = self.int(Type::I64, 0);
        let out = self.new_array(element, none, Region::Both);
        let own = first.get(from..).unwrap_or_default();
        let passed = self.passed_among((own, 0), list);
        for (value, is_there) in own.iter().zip(passed) {
            let (add, next) = (self.body.block(), self.body.block());
            self.body.branch(is_there, add, next);
            self.body.go_to(add);
            self.append_taken(out, *value, element, span)?;
            self.body.jump(next);
            self.body.go_to(next);
        }
        let [list] = list else { return Ok(out) };
        let Type::Array(held) = self.ty(*list) else { return self.fail(span, "this type of a rest parameter") };
        let start = i64::from(index(from.saturating_sub(first.len())));
        self.each_index(*list, start, |f, at, _, _| {
            let value = f.element(*list, at, &held);
            f.append_taken(out, value, element, span)
        })?;
        Ok(out)
    }

    /// Whether a call passes each of `values`, before those of `list` if it has one: it does with the first `required`
    /// ones, with one that is not `undefined`, and when it passes a later one.
    pub fn passed_among(&mut self, (values, required): (&[Value], usize), list: &[Value]) -> Vec<Value> {
        if values.is_empty() {
            return Vec::new();
        }
        let mut later = match list {
            [list] => {
                let (length, none) = (self.length(*list), self.int(Type::I64, 0));
                self.compare(IntCond::Sgt, length, none)
            }
            _ => self.boolean(false),
        };
        let mut out = Vec::new();
        for (place, value) in values.iter().enumerate().rev() {
            let is_there = if place < required {
                self.boolean(true)
            } else {
                let is_none = self.holds(*value, |ty| *ty == Type::Undefined);
                self.not(is_none)
            };
            later = self.binary(BinaryOp::Bor, is_there, later, Type::I1);
            out.push(later);
        }
        out.reverse();
        out
    }

    /// Appends `value` to `list`, an array of `element`; it throws when it is none.
    fn append_taken(&mut self, list: Value, value: Value, element: &Type, span: Span) -> Lower<()> {
        let value = self.taken(value, element, true);
        let value = self.convert(value, element, span)?;
        self.push(list, value);
        Ok(())
    }
}
