//! The natural order of `rt:collections` (023 FR-003, FR-005): the one that the declared type of two values gives. Two
//! tuples, or two objects of a type without a class, have the order of their first parts that differ. An object with the
//! method of `Comparable` says it itself, through a function of the module. For two values without an order the code
//! calls another function of the module, which throws.

use rtc_ir::inst::{BinaryOp, ConvertOp, FloatCond, IntCond, IntOp, Op, Overflow};
use rtc_ir::{BlockId, Type, Value};
use rtc_swc::ast::{BinaryOp as Operator, Expr};
use rtc_swc::common::Span;
use rtc_types::intern::well_known;

use crate::context::{FunctionCx, Lower};
use crate::hashable::{Key, Parts};

/// The method of `Comparable`.
const METHODS: [&str; 1] = ["compareTo"];

impl FunctionCx<'_, '_> {
    /// The call at `span` of `naturalOrder`: the two values, the function for objects of `Comparable` and the one for
    /// values without an order. It gives less than 0, 0 or more than 0, as an `i32`.
    pub fn natural_order(&mut self, args: &[&Expr], span: Span) -> Lower<Value> {
        let types = self.cx.given(span).first().map(|ty| self.cx.concrete(*ty));
        let Some(types) = types.map(|ty| self.cx.type_members(ty)) else {
            return self.fail(span, "the order of values of no type");
        };
        let [one, other, own, none] = *args else {
            return self.fail(span, "the arguments of the natural order");
        };
        let (one, other) = (self.expr(one)?, self.expr(other)?);
        self.natural([one, other], &Key::new(types, own, &METHODS, span), none)
    }

    /// The order of two values of one type.
    fn natural(&mut self, [one, other]: [Value; 2], key: &Key<'_>, none: &Expr) -> Lower<Value> {
        match self.ty(one) {
            Type::Union(_) => self.per_member(one, &Type::I32, |f, inner, member| {
                f.natural_in_union([inner, other], member, key, none).map(Some)
            }),
            Type::Undefined | Type::Null => Ok(self.int(Type::I32, 0)),
            Type::I1 => {
                let [not_one, not_other] = [one, other].map(|value| self.not(value));
                let less = self.binary(BinaryOp::Band, not_one, other, Type::I1);
                let more = self.binary(BinaryOp::Band, one, not_other, Type::I1);
                Ok(self.sign(less, more))
            }
            Type::Str => Ok(self.binary(BinaryOp::Strcmp, one, other, Type::I32)),
            ty if ty.is_float() || ty.int_bits().is_some() || ty == Type::BigInt => {
                self.natural_of_numbers([one, other], key.span)
            }
            ty if self.cx.is_tuple(&ty) && !key.is_endless() => {
                let (ones, others) = (self.positions(one, key.span)?, self.positions(other, key.span)?);
                let (join, out) = self.join(Type::I32);
                for (position, (one, other)) in ones.into_iter().zip(others).enumerate() {
                    let of = key.of(self.key_elements(&key.types, &ty, position));
                    let order = self.natural([one, other], &of, none)?;
                    self.unless_equal(order, join);
                }
                Ok(self.equal_so_far(join, out))
            }
            Type::Ptr => self.natural_of_objects([one, other], key, none),
            _ => self.call_module_function(none, &[], key.span),
        }
    }

    /// The order of `inner`, which is of the type `member` of a union, and of a value of that union. Values of two
    /// types have none.
    fn natural_in_union(
        &mut self,
        [inner, other]: [Value; 2],
        member: &Type,
        key: &Key<'_>,
        none: &Expr,
    ) -> Lower<Value> {
        let (same, differs) = (self.body.block(), self.body.block());
        let (join, out) = self.join(Type::I32);
        let holds = self.holds(other, |ty| ty == member);
        self.body.branch(holds, same, differs);
        self.body.go_to(differs);
        let order = self.call_module_function(none, &[], key.span)?;
        self.body.jump_with(join, order);
        self.body.go_to(same);
        let other = self.payload(other, member);
        let order = self.natural([inner, other], key, none)?;
        self.body.jump_with(join, order);
        self.body.go_to(join);
        Ok(out)
    }

    fn natural_of_objects(&mut self, [one, other]: [Value; 2], key: &Key<'_>, none: &Expr) -> Lower<Value> {
        match self.key_parts(key) {
            Some(Parts::Own) => self.own_key(&[one, other], key),
            Some(Parts::Properties(mut names)) => {
                names.sort_unstable();
                let (join, out) = self.join(Type::I32);
                for name in names {
                    let of = key.of(self.key_property(&key.types, &name));
                    let parts = [self.key_part(one, key, &name)?, self.key_part(other, key, &name)?];
                    let order = self.natural(parts, &of, none)?;
                    self.unless_equal(order, join);
                }
                Ok(self.equal_so_far(join, out))
            }
            None => self.call_module_function(none, &[], key.span),
        }
    }

    /// The order of two numbers of one type. A NaN comes after any other, so the order is total.
    fn natural_of_numbers(&mut self, numbers: [Value; 2], span: Span) -> Lower<Value> {
        let types = [well_known::NUMBER; 2];
        let mut less = self.operator(Operator::Lt, numbers, types, span)?;
        let mut more = self.operator(Operator::Gt, numbers, types, span)?;
        if self.ty(numbers[0]).is_float() {
            let [one, other] = numbers.map(|number| self.float(FloatCond::Ne, number, number));
            let [is_one, is_other] = [one, other].map(|is_nan| self.not(is_nan));
            let before = self.binary(BinaryOp::Band, is_one, other, Type::I1);
            let after = self.binary(BinaryOp::Band, one, is_other, Type::I1);
            less = self.binary(BinaryOp::Bor, less, before, Type::I1);
            more = self.binary(BinaryOp::Bor, more, after, Type::I1);
        }
        Ok(self.sign(less, more))
    }

    /// -1 when `less` holds, 1 when `more` does, and 0 when none does.
    fn sign(&mut self, less: Value, more: Value) -> Value {
        let [less, more] = [less, more].map(|holds| self.convert_op(ConvertOp::Uext, holds, Type::I32));
        let args = [more, less];
        self.body.emit(Op::Int { op: IntOp::Sub, overflow: Overflow::Wrapping, unsigned: false, args }, Type::I32)
    }

    /// Goes on when `order` is 0, and jumps to `join` with it when it is not.
    fn unless_equal(&mut self, order: Value, join: BlockId) {
        let (next, differs) = (self.body.block(), self.body.block());
        let zero = self.int(Type::I32, 0);
        let is_equal = self.compare(IntCond::Eq, order, zero);
        self.body.branch(is_equal, next, differs);
        self.body.go_to(differs);
        self.body.jump_with(join, order);
        self.body.go_to(next);
    }

    /// `out`, the parameter of `join`, which is 0 here.
    fn equal_so_far(&mut self, join: BlockId, out: Value) -> Value {
        let zero = self.int(Type::I32, 0);
        self.body.jump_with(join, zero);
        self.body.go_to(join);
        out
    }
}
