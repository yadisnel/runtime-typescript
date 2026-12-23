//! The `number` variables that 008 holds as `i64` (004 FR-008, 009 T024). The place of one has the integer, and a read
//! gives the `number` it is. What needs an integer (an index, the test of a loop, a step) takes the one of the place, so
//! a loop over an array has no conversion, and any other operation sees a `number`.

use rtc_ir::inst::{IntOp, Overflow};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::BinaryOp;
use rtc_types::ir::SymbolId;

use crate::assign::Reference;
use crate::captures::declared;
use crate::context::{FunctionCx, ModuleCx};
use crate::places::Place;

/// The largest whole number with every smaller one.
const MAX_EXACT: f64 = 9_007_199_254_740_991.0;

impl ModuleCx<'_> {
    /// The type of the place of the variable `symbol`, whose values are of type `ty`.
    pub fn held_type(&self, symbol: SymbolId, ty: Type) -> Type {
        let is_whole = self.shared.analysis.integers.contains_key(&declared(self.program(), symbol));
        if is_whole && ty == Type::F64 { Type::I64 } else { ty }
    }
}

impl FunctionCx<'_, '_> {
    /// `whole`, an integer where a `number` is exact, as a `number` known to be it.
    pub fn whole_number(&mut self, whole: Value) -> Value {
        let number = self.as_number(whole);
        self.body.is_whole(number, whole);
        number
    }

    /// `value`, of the type `held` of a place, as one of the type of its variable.
    pub fn taken_out(&mut self, value: Value, ty: &Type) -> Value {
        if *ty == Type::F64 && self.ty(value) == Type::I64 { self.whole_number(value) } else { value }
    }

    /// The integers that two numbers are, when both are known.
    pub fn both_whole(&mut self, left: Value, right: Value) -> Option<[Value; 2]> {
        let known =
            [left, right].map(|number| self.body.whole_of(number).is_some() || self.whole_constant(number).is_some());
        // Two constants need no integer.
        if known != [true, true] || [left, right].iter().all(|number| self.body.whole_of(*number).is_none()) {
            return None;
        }
        Some([left, right].map(|number| {
            let constant = self.whole_constant(number);
            self.body.whole_of(number).unwrap_or_else(|| self.int(Type::I64, constant.unwrap_or_default()))
        }))
    }

    /// The whole number that the constant `number` is.
    pub fn whole_constant(&self, number: Value) -> Option<i64> {
        let value = self.body.number_at(number)?;
        if value.fract() != 0.0 || value.abs() > MAX_EXACT {
            return None;
        }
        // The text of a whole number of this size is exact.
        format!("{value:.0}").parse().ok()
    }

    /// `left op right`, which goes to the place `target`: on integers when it holds one, whose range 008 proved.
    pub fn stepped_whole(&mut self, target: &Reference, op: BinaryOp, [left, right]: [Value; 2]) -> Option<Value> {
        let op = match op {
            BinaryOp::Add => IntOp::Add,
            BinaryOp::Sub => IntOp::Sub,
            BinaryOp::Mul => IntOp::Mul,
            _ => return None,
        };
        let Reference::Binding(symbol) = target else { return None };
        let Some(Place::Value(var)) = self.places.get(symbol).copied() else { return None };
        if self.body.vars[var.0] != Type::I64 || self.ty(left) != Type::F64 {
            return None;
        }
        let [left, right] = self.both_whole(left, right)?;
        let op = Op::Int { op, overflow: Overflow::Wrapping, unsigned: false, args: [left, right] };
        let whole = self.body.emit(op, Type::I64);
        Some(self.whole_number(whole))
    }
}
