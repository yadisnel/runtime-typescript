//! Arrays and tuples: literals, elements, `length` and `push`. An array has no holes (003), so an element is read only
//! below the length and written up to it.

use rtc_analysis::escape::ops::AllocationKind;
use rtc_ir::inst::{ConvertOp, FloatCond, IntCond, IntOp, Overflow, UnaryOp};
use rtc_ir::{Field, Op, Type, Value};
use rtc_swc::ast::{ArrayLit, Expr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Type as Checked, TypeId};

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::ssa::index;
use crate::text::TUPLE;

impl ModuleCx<'_> {
    /// The type of a tuple with these elements: a shape whose fields are the positions.
    pub fn tuple(&mut self, elements: &[TypeId], span: Span) -> Lower<Type> {
        let types = elements.iter().map(|e| self.value_type(*e, span)).collect::<Lower<Vec<_>>>()?;
        Ok(self.tuple_of(types))
    }

    /// The same, of the elements `types`.
    pub fn tuple_of(&mut self, types: Vec<Type>) -> Type {
        let texts: Vec<String> = types.iter().map(|ty| self.identity(ty)).collect();
        let fields = types.into_iter().enumerate().map(|(i, ty)| Field { name: i.to_string(), ty, optional: false });
        let fields = fields.collect();
        self.shape(&format!("{TUPLE}{}", texts.join(".")), fields)
    }

    /// Whether `ty` is the type of a tuple.
    pub fn is_tuple(&self, ty: &Type) -> bool {
        matches!(ty, Type::Struct(shape) if self.out.shapes[*shape as usize].name.starts_with(TUPLE))
    }

    /// Whether `ty` is the type of an array or of a tuple.
    pub fn is_list(&self, ty: &Type) -> bool {
        matches!(ty, Type::Array(_)) || self.is_tuple(ty)
    }

    /// The type of the elements of the tuple type `ty` from the position `from` on; any other type as it is.
    pub fn tuple_from(&self, ty: TypeId, from: usize) -> TypeId {
        let Checked::Tuple { elements, shape, .. } = self.structure(self.concrete(ty)) else { return ty };
        self.shared.types.borrow_mut().tuple_from(&elements, shape, from)
    }

    /// How many elements a tuple has; none for any other type.
    pub fn tuple_size(&self, ty: &Type) -> Option<usize> {
        let Type::Struct(shape) = ty else { return None };
        self.is_tuple(ty).then(|| self.out.shapes[*shape as usize].fields.len())
    }
}

impl FunctionCx<'_, '_> {
    /// The length of an array, as an integer.
    pub fn length(&mut self, array: Value) -> Value {
        self.body.emit(Op::Unary { op: UnaryOp::ArrayLen, arg: array }, Type::I64)
    }

    /// An integer as a `number`.
    pub fn as_number(&mut self, value: Value) -> Value {
        self.body.emit(Op::Convert { op: ConvertOp::Sitof, ty: Type::F64, arg: value }, Type::F64)
    }

    pub fn compare(&mut self, cond: IntCond, left: Value, right: Value) -> Value {
        self.body.emit(Op::Icmp { cond, args: [left, right] }, Type::I1)
    }

    /// Runs `body` with each index of `array` from `from` on, below the length it has at that step. `next` is where the
    /// body goes on with the following index.
    pub fn each_index(
        &mut self,
        array: Value,
        from: i64,
        body: impl FnOnce(&mut Self, Value, rtc_ir::BlockId, rtc_ir::BlockId) -> Lower<()>,
    ) -> Lower<()> {
        self.each_step(from, |f| f.length(array), body)
    }

    /// Runs `body` with each number from 0 on, below `end`.
    pub fn each_below(&mut self, end: Value, body: impl FnOnce(&mut Self, Value) -> Lower<()>) -> Lower<()> {
        self.each_step(0, |_| end, |f, at, _, _| body(f, at))
    }

    /// Runs `body` with each number from `from` on, below what `end` gives at that step.
    fn each_step(
        &mut self,
        from: i64,
        end: impl FnOnce(&mut Self) -> Value,
        body: impl FnOnce(&mut Self, Value, rtc_ir::BlockId, rtc_ir::BlockId) -> Lower<()>,
    ) -> Lower<()> {
        let position = self.body.var(Type::I64);
        let start = self.int(Type::I64, from);
        self.body.set(position, start);
        let (head, inside, next, exit) = (self.body.block(), self.body.block(), self.body.block(), self.body.block());
        self.body.jump(head);
        self.body.go_to(head);
        let (at, end) = (self.body.get(position), end(self));
        let more = self.compare(IntCond::Slt, at, end);
        self.body.branch(more, inside, exit);
        self.body.go_to(inside);
        body(self, at, next, exit)?;
        self.body.jump(next);
        self.body.go_to(next);
        let at = self.body.get(position);
        let following = self.following(at);
        self.body.set(position, following);
        self.body.jump(head);
        self.body.go_to(exit);
        Ok(())
    }

    /// The position after `at`.
    pub fn following(&mut self, at: Value) -> Value {
        let one = self.int(Type::I64, 1);
        let add = Op::Int { op: IntOp::Add, overflow: Overflow::Wrapping, unsigned: false, args: [at, one] };
        self.body.emit(add, Type::I64)
    }

    /// The element of `array` at an index below its length.
    pub fn element(&mut self, array: Value, at: Value, element: &Type) -> Value {
        self.body.emit(Op::LoadElem { array, index: at }, element.clone())
    }

    /// An array literal: an array, or the object of a tuple.
    pub fn array_literal(&mut self, expr: &Expr, literal: &ArrayLit) -> Lower<Value> {
        let ty = self.type_at(expr)?;
        let element = match &ty {
            Type::Array(element) => (**element).clone(),
            Type::Struct(shape) => return self.tuple_literal(*shape, literal),
            other => return self.fail(literal.span, format!("an array literal of type {other}")),
        };
        let capacity = self.int(Type::I64, i64::from(index(literal.elems.len())));
        let region = self.cx.region_of(AllocationKind::Array, literal.span)?;
        let array = self.new_array(&element, capacity, region);
        if literal.elems.is_empty() && element == Type::Undefined {
            self.fresh.insert(array, region);
        }
        for item in literal.elems.iter().flatten() {
            let value = self.expr(&item.expr)?;
            if item.spread.is_some() {
                let types = [self.checked(&item.expr)?];
                self.append(array, value, &types, item.expr.span())?;
            } else {
                let value = self.fitted(value, &element, item.expr.span())?;
                self.push(array, value);
            }
        }
        Ok(array)
    }

    fn tuple_literal(&mut self, shape: u32, literal: &ArrayLit) -> Lower<Value> {
        let types: Vec<Type> = self.cx.out.shapes[shape as usize].fields.iter().map(|f| f.ty.clone()).collect();
        let region = self.cx.region_of(AllocationKind::Object, literal.span)?;
        let object = self.alloc(Type::Struct(shape), region);
        let mut positions = types.iter().enumerate().map(|(i, ty)| (index(i), ty));
        for item in literal.elems.iter().flatten() {
            let value = self.expr(&item.expr)?;
            let parts = if item.spread.is_some() { self.positions(value, item.expr.span())? } else { vec![value] };
            for (part, (position, ty)) in parts.into_iter().zip(&mut positions) {
                let part = self.fitted(part, ty, item.expr.span())?;
                self.store_field(object, position, part);
            }
        }
        self.fresh.insert(object, region);
        Ok(object)
    }

    /// The elements of `tuple`, in order.
    pub fn positions(&mut self, tuple: Value, span: Span) -> Lower<Vec<Value>> {
        let ty = self.ty(tuple);
        let Some(size) = self.cx.tuple_size(&ty) else {
            return self.fail(span, "a spread of any length where each value has its place");
        };
        Ok((0..size).map(|at| self.load_field(tuple, index(at), self.cx.field_of(&ty, at))).collect())
    }

    /// The whole part of a `number`: 0 for a NaN, and the nearest `i64` for one out of its range.
    pub fn whole(&mut self, value: Value) -> Value {
        if let Some(whole) = self.body.whole_of(value) {
            return whole;
        }
        if let Some(whole) = self.whole_constant(value) {
            return self.int(Type::I64, whole);
        }
        self.body.emit(Op::Convert { op: ConvertOp::Ftosi, ty: Type::I64, arg: value }, Type::I64)
    }

    /// `at`, a `number`, as an integer, and whether it is one.
    pub fn exact_index(&mut self, at: Value) -> (Value, Value) {
        let int = self.whole(at);
        let back = self.as_number(int);
        (int, self.float(FloatCond::Eq, back, at))
    }

    /// `array[at]`: `undefined` when `at` is not the index of an element.
    pub fn read_element(&mut self, array: Value, at: Value, element: &Type, span: Span) -> Lower<Value> {
        let length = self.length(array);
        self.read_within(length, at, element, span, |f, at| f.element(array, at, element))
    }

    /// What `held` gives, an `element`, for the integer `at` when it is a whole number below `length`, and `undefined`
    /// for any other.
    pub fn read_within(
        &mut self,
        length: Value,
        at: Value,
        element: &Type,
        span: Span,
        value: impl FnOnce(&mut Self, Value) -> Value,
    ) -> Lower<Value> {
        let ty = self.cx.union(&[element.clone(), Type::Undefined]);
        let (join, out) = self.join(ty.clone());
        let (whole, held, missing) = (self.body.block(), self.body.block(), self.body.block());
        let int = if let Some(int) = self.body.whole_of(at) {
            self.body.jump(whole);
            int
        } else {
            let (int, exact) = self.exact_index(at);
            self.body.branch(exact, whole, missing);
            int
        };
        self.body.go_to(whole);
        // Unsigned, a negative index is above any length.
        let below = self.compare(IntCond::Ult, int, length);
        self.body.branch(below, held, missing);
        self.body.go_to(held);
        let value = value(self, int);
        let value = self.convert(value, &ty, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(missing);
        let undefined = self.undefined();
        let undefined = self.convert(undefined, &ty, span)?;
        self.body.jump_with(join, undefined);
        self.body.go_to(join);
        Ok(out)
    }

    /// `tuple[at]`: `undefined` when `at` is not the index of an element.
    pub fn read_position(&mut self, tuple: Value, at: Value, span: Span) -> Lower<Value> {
        let ty = self.ty(tuple);
        let mut ways = Vec::new();
        for position in 0..self.cx.tuple_size(&ty).unwrap_or_default() {
            let (chosen, next) = (self.body.block(), self.body.block());
            let wanted = self.number(f64::from(index(position)));
            let is_here = self.float(FloatCond::Eq, at, wanted);
            self.body.branch(is_here, chosen, next);
            self.body.go_to(chosen);
            ways.push((chosen, self.load_field(tuple, index(position), self.cx.field_of(&ty, position))));
            self.body.go_to(next);
        }
        let missing = self.body.block();
        self.body.jump(missing);
        self.body.go_to(missing);
        ways.push((missing, self.undefined()));
        self.join_ways(ways, span)
    }

    /// `array.length = value`: any value but a whole number up to the length throws `ERR_INDEX_GAP`.
    pub fn write_length(&mut self, array: Value, value: Value) {
        let (whole, kept, gap) = (self.body.block(), self.body.block(), self.body.block());
        let (int, exact) = self.exact_index(value);
        let length = self.length(array);
        self.body.branch(exact, whole, gap);
        self.body.go_to(whole);
        let within = self.compare(IntCond::Ule, int, length);
        self.body.branch(within, kept, gap);
        self.body.go_to(gap);
        self.call_runtime("rt_index_gap_fail", vec![int, length]);
        self.body.end(Op::Unreachable);
        self.body.go_to(kept);
        self.body.effect(Op::ArrayTruncate { array, length: int });
    }

    /// `array[at] = value`: at the length it appends, and any other index that names no element throws
    /// `ERR_INDEX_GAP`.
    pub fn write_element(&mut self, array: Value, at: Value, value: Value) {
        let blocks: Vec<_> = (0..6).map(|_| self.body.block()).collect();
        let [whole, held, outside, grow, gap, next] = blocks[..] else { return };
        let (int, exact) = self.exact_index(at);
        let length = self.length(array);
        self.body.branch(exact, whole, gap);
        self.body.go_to(whole);
        let below = self.compare(IntCond::Ult, int, length);
        self.body.branch(below, held, outside);
        self.body.go_to(held);
        self.store_element(array, int, value);
        self.body.jump(next);
        self.body.go_to(outside);
        let end = self.compare(IntCond::Eq, int, length);
        self.body.branch(end, grow, gap);
        self.body.go_to(grow);
        self.push(array, value);
        self.body.jump(next);
        self.body.go_to(gap);
        self.call_runtime("rt_index_gap_fail", vec![int, length]);
        self.body.end(Op::Unreachable);
        self.body.go_to(next);
    }
}
