//! Arrays and tuples: literals, elements, `length` and `push`. An array has no holes (003), so an element is read only
//! below the length and written up to it.

use rtc_ir::inst::{ConvertOp, FloatCond, IntCond, IntOp, Overflow, Region, UnaryOp};
use rtc_ir::{Field, Op, Type, Value};
use rtc_swc::ast::{ArrayLit, Expr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::TypeId;

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::ssa::index;

impl ModuleCx<'_> {
    /// The type of a tuple with these elements: a shape whose fields are the positions.
    pub fn tuple(&mut self, elements: &[TypeId], span: Span) -> Lower<Type> {
        let types = elements.iter().map(|e| self.value_type(*e, span)).collect::<Lower<Vec<_>>>()?;
        let texts: Vec<String> = types.iter().map(|ty| self.identity(ty)).collect();
        let fields = types.into_iter().enumerate().map(|(i, ty)| Field { name: i.to_string(), ty, optional: false });
        let fields = fields.collect();
        Ok(self.shape(&format!("@tuple.{}", texts.join(".")), fields))
    }

    /// How many elements a tuple has; none for any other type.
    pub fn tuple_size(&self, ty: &Type) -> Option<usize> {
        let Type::Struct(shape) = ty else { return None };
        Some(self.out.shapes[*shape as usize].fields.len())
    }
}

impl FunctionCx<'_, '_> {
    /// An empty array of `element` with room for `capacity`.
    pub fn new_array(&mut self, element: &Type, capacity: Value) -> Value {
        let ty = Type::array(element.clone());
        self.body.emit(Op::Alloc { region: Region::Heap, ty: ty.clone(), capacity: Some(capacity) }, ty)
    }

    pub fn push(&mut self, array: Value, value: Value) {
        let barrier = self.cx.out.is_collected(self.body.type_of(value));
        self.body.effect(Op::ArrayPush { array, value, barrier });
    }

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
        let position = self.body.var(Type::I64);
        let start = self.int(Type::I64, from);
        self.body.set(position, start);
        let (head, inside, next, exit) = (self.body.block(), self.body.block(), self.body.block(), self.body.block());
        self.body.jump(head);
        self.body.go_to(head);
        let (at, length) = (self.body.get(position), self.length(array));
        let more = self.compare(IntCond::Slt, at, length);
        self.body.branch(more, inside, exit);
        self.body.go_to(inside);
        body(self, at, next, exit)?;
        self.body.jump(next);
        self.body.go_to(next);
        let (at, one) = (self.body.get(position), self.int(Type::I64, 1));
        let add = Op::Int { op: IntOp::Add, overflow: Overflow::Wrapping, unsigned: false, args: [at, one] };
        let following = self.body.emit(add, Type::I64);
        self.body.set(position, following);
        self.body.jump(head);
        self.body.go_to(exit);
        Ok(())
    }

    /// The element of `array` at an index below its length.
    pub fn element(&mut self, array: Value, at: Value, element: &Type) -> Value {
        self.body.emit(Op::LoadElem { array, index: at }, element.clone())
    }

    /// Appends to `target` the elements of `source` from `from` on.
    pub fn append(&mut self, target: Value, source: Value, from: i64, span: Span) -> Lower<()> {
        let (Type::Array(to), Type::Array(of)) = (self.ty(target), self.ty(source)) else {
            return self.fail(span, "a spread of a value that is not an array");
        };
        self.each_index(source, from, |f, at, _, _| {
            let value = f.element(source, at, &of);
            let value = f.fitted(value, &to, span)?;
            f.push(target, value);
            Ok(())
        })
    }

    /// A new array with the elements of `first` and then those of `second`.
    pub fn concatenated(&mut self, first: Value, second: Value, span: Span) -> Lower<Value> {
        let Type::Array(element) = self.ty(first) else { return self.fail(span, "a list that is not an array") };
        let capacity = self.length(first);
        let out = self.new_array(&element, capacity);
        self.append(out, first, 0, span)?;
        self.append(out, second, 0, span)?;
        Ok(out)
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
        let array = self.new_array(&element, capacity);
        for item in literal.elems.iter().flatten() {
            let value = self.expr(&item.expr)?;
            if item.spread.is_some() {
                self.append(array, value, 0, item.expr.span())?;
            } else {
                let value = self.fitted(value, &element, item.expr.span())?;
                self.push(array, value);
            }
        }
        Ok(array)
    }

    fn tuple_literal(&mut self, shape: u32, literal: &ArrayLit) -> Lower<Value> {
        let types: Vec<Type> = self.cx.out.shapes[shape as usize].fields.iter().map(|f| f.ty.clone()).collect();
        let object = self.alloc(Type::Struct(shape));
        for (position, (item, ty)) in literal.elems.iter().flatten().zip(types).enumerate() {
            if item.spread.is_some() {
                return self.fail(literal.span, "a spread in a tuple");
            }
            let value = self.expr(&item.expr)?;
            let value = self.fitted(value, &ty, item.expr.span())?;
            self.store_field(object, index(position), value);
        }
        Ok(object)
    }

    /// The whole part of a `number`: 0 for a NaN, and the nearest `i64` for one out of its range.
    pub fn whole(&mut self, value: Value) -> Value {
        self.body.emit(Op::Convert { op: ConvertOp::Ftosi, ty: Type::I64, arg: value }, Type::I64)
    }

    /// `at`, a `number`, as an integer, and whether it is one.
    fn exact_index(&mut self, at: Value) -> (Value, Value) {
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
        let (int, exact) = self.exact_index(at);
        self.body.branch(exact, whole, missing);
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
        let barrier = self.cx.out.is_collected(self.body.type_of(value));
        self.body.effect(Op::StoreElem { array, index: int, value, barrier });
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
