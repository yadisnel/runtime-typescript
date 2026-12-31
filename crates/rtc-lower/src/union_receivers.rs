//! The calls of a member of a value that is one of several arrays, each with its elements held in its own way:
//! `(number[] | string[]).map(f)` calls the `map` of the array it is.

use rtc_ir::{Op, Type, Value};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::TypeId;
use rtc_types::ir::SymbolId;

use crate::calls::Arguments;
use crate::context::{FunctionCx, Lower};

/// One of the functions that a call may be of.
struct Callee {
    name: String,
    params: Vec<Type>,
    ret: Type,
}

impl FunctionCx<'_, '_> {
    /// The call of the function `symbol` with the type arguments of the one of `lists` that the receiver asks for: the
    /// value `first`, or else the first of `arguments`.
    pub fn call_for_each_array(
        &mut self,
        (symbol, lists): (SymbolId, &[Vec<TypeId>]),
        first: Option<Value>,
        arguments: &Arguments<'_>,
    ) -> Lower<Value> {
        let span = arguments.span;
        let callees = lists.iter().map(|given| self.callee_of(symbol, given, span)).collect::<Lower<Vec<_>>>()?;
        let mut values: Vec<Value> = first.into_iter().collect();
        for arg in arguments.args {
            if arg.spread.is_some() {
                return self.fail(arg.expr.span(), "spread arguments for a value that may be one of several arrays");
            }
            values.push(self.expr(&arg.expr)?);
        }
        let Some((receiver, others)) = values.split_first() else { return self.fail(span, "a call of this value") };
        // A function that returns nothing gives `undefined`.
        let given = |callee: &Callee| if callee.ret == Type::Void { Type::Undefined } else { callee.ret.clone() };
        let returned: Vec<Type> = callees.iter().map(given).collect();
        let result = self.cx.union(&returned);
        if !matches!(self.ty(*receiver), Type::Union(_)) {
            return self.call_for_array(&callees, (*receiver, others), (&result, span));
        }
        self.per_member(*receiver, &result, |f, list, _| {
            f.call_for_array(&callees, (list, others), (&result, span)).map(Some)
        })
    }

    /// The function `symbol` with the type arguments `given`.
    fn callee_of(&mut self, symbol: SymbolId, given: &[TypeId], span: Span) -> Lower<Callee> {
        let (name, ty) = self.function_called(symbol, (given, None), span, span)?;
        if self.cx.has_rest(ty) {
            return self.fail(span, "a list of arguments for a value that may be one of several arrays");
        }
        let signature = self.cx.signature_of(ty, span)?;
        Ok(Callee { name, params: signature.params, ret: signature.ret })
    }

    /// The call, with the arguments `others`, of the one of `callees` that takes `list`.
    fn call_for_array(
        &mut self,
        callees: &[Callee],
        (list, others): (Value, &[Value]),
        (result, span): (&Type, Span),
    ) -> Lower<Value> {
        let ty = self.ty(list);
        let seen = self.cx.iterated_as(&ty);
        let wanted = [Some(ty.clone()), seen];
        let of_list = wanted
            .into_iter()
            .flatten()
            .find_map(|first| callees.iter().find(|callee| callee.params.first() == Some(&first)));
        // The last one is for an object that is no list.
        let of_object = callees
            .last()
            .filter(|callee| ty == Type::Ptr && callee.params.first().is_some_and(|first| self.cx.is_view(first)));
        let Some(callee) = of_list.or(of_object) else {
            return self.fail(span, "a call of this value");
        };
        let mut args = vec![self.convert(list, &callee.params[0], span)?];
        for (position, param) in callee.params.iter().enumerate().skip(1) {
            let value = match others.get(position - 1) {
                Some(value) => *value,
                None => self.undefined(),
            };
            let value = self.as_test(value, param, span)?;
            args.push(self.convert(value, param, span)?);
        }
        let value = self.call_op(Op::Call { function: callee.name.clone(), args }, callee.ret.clone());
        self.convert(value, result, span)
    }
}
