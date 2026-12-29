//! The calls of a member of a value that may be an array, a string or another value of the library, or any other object
//! (019 FR-017): the code asks what the value is, and each kind runs its own function.

use rtc_analysis::escape::Region;
use rtc_analysis::mono::kinds;
use rtc_ir::inst::IntCond;
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{Expr, MemberExpr};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;
use rtc_types::ir::SymbolId;
use rtc_types::lang_kinds::is_change;

use crate::alloc::REGION_HEAP;
use crate::assign::Reference;
use crate::calls::Arguments;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::ssa::index;

/// What a call with a `?.` does with a function kept in a field.
type Ready<'c, 'm, 'a> = &'c dyn Fn(&mut FunctionCx<'m, 'a>, Value) -> Lower<Value>;

/// What the call runs when its receiver is of one type.
struct Kind {
    receiver: Type,
    symbol: Option<SymbolId>,
    given: Vec<TypeId>,
}

/// A call of a member.
struct Called<'c, 'm, 'a> {
    member: &'c MemberExpr,
    name: String,
    callee: &'c Expr,
    arguments: &'c Arguments<'c>,
    ready: Ready<'c, 'm, 'a>,
    kinds: Vec<Kind>,
    result: Type,
}

impl ModuleCx<'_> {
    /// What the call at `span` runs for each kind of receiver of the library.
    fn kinds_at(&mut self, span: Span) -> Lower<Vec<Kind>> {
        let calls = kinds(self.shared.model, &mut self.shared.types.borrow_mut(), (self.file, span), &self.env);
        let kinds = calls.into_iter().map(|call| {
            let receiver = self.value_type(call.receiver, span)?;
            Ok(Kind { receiver, symbol: call.symbol, given: call.arguments })
        });
        kinds.collect()
    }
}

impl<'m, 'a> FunctionCx<'m, 'a> {
    /// The call of the member of `object` that `callee` names, when `object` may be of the library or any other object;
    /// none when its type is only one of the two.
    pub fn call_by_kind(
        &mut self,
        (member, name): (&MemberExpr, &str),
        object: Value,
        callee: &Expr,
        arguments: &Arguments<'_>,
        ready: Ready<'_, 'm, 'a>,
    ) -> Lower<Option<Value>> {
        let span = arguments.span;
        let kinds = self.cx.kinds_at(span)?;
        let ty = self.ty(object);
        let parts = self.cx.members(&ty);
        if kinds.is_empty() {
            return Ok(None);
        }
        let result = self.result_of_member(callee, span)?;
        let call = Called { member, name: name.to_owned(), callee, arguments, ready, kinds, result };
        if parts.len() < 2 {
            return self.call_of_kind(object, &call).map(Some);
        }
        let result = call.result.clone();
        let value = self.per_member(object, &result, |f, part, ty| {
            // The checker took the call: what is missing went to the end of a `?.`.
            if matches!(ty, Type::Undefined | Type::Null) { Ok(None) } else { f.call_of_kind(part, &call).map(Some) }
        });
        value.map(Some)
    }

    /// What the call of `callee`, a member, gives.
    fn result_of_member(&mut self, callee: &Expr, span: Span) -> Lower<Type> {
        let ty = match self.cx.program().union_signature(self.cx.file, span) {
            Some(ty) => ty,
            None => self.checked(callee)?,
        };
        let Some(ty) = self.cx.callable(ty) else { return self.fail(span, "a call of this value") };
        let given = self.cx.given(span);
        let ty = self.cx.called_with(ty, &given, span);
        let result = self.cx.signature_of(ty, span)?.ret;
        Ok(if result == Type::Void { Type::Undefined } else { result })
    }

    /// The call when the receiver is `value`, of one type.
    fn call_of_kind(&mut self, value: Value, called: &Called<'_, 'm, 'a>) -> Lower<Value> {
        let (ty, span) = (self.ty(value), called.arguments.span);
        if let Some(kind) = called.kinds.iter().find(|kind| kind.receiver == ty) {
            return self.call_of_library(value, kind, called);
        }
        if matches!(ty, Type::Closure(_)) {
            return self.call_of_function(value, called);
        }
        if self.cx.tuple_size(&ty).is_some() && !is_change(&called.name) {
            let elements = self.elements_of_tuple(value, span)?;
            let ty = self.ty(elements);
            if let Some(kind) = called.kinds.iter().find(|kind| kind.receiver == ty) {
                return self.call_of_library(elements, kind, called);
            }
        }
        let mut receivers = Vec::new();
        let of = self.checked(&called.member.obj)?;
        for receiver in self.cx.type_members(of) {
            let ty = self.cx.value_type(receiver, span)?;
            if self.cx.members(&ty).contains(&Type::Ptr) {
                receivers.push(receiver);
            }
        }
        let lists = Type::array(self.cx.unknown());
        let list = called.kinds.iter().find(|kind| kind.receiver == lists);
        let Some(list) = list.filter(|_| self.may_be_list(value, &receivers)) else {
            return self.call_of_object(value, receivers, called);
        };
        self.if_list_or(
            value,
            (&called.result, span),
            |f, object| {
                let elements = f.listed(object, is_change(&called.name));
                f.call_of_library(elements, list, called)
            },
            |f| f.call_of_object(value, receivers, called),
        )
    }

    /// A new array with the elements of `tuple`.
    fn elements_of_tuple(&mut self, tuple: Value, span: Span) -> Lower<Value> {
        let ty = self.ty(tuple);
        let size = self.cx.tuple_size(&ty).unwrap_or_default();
        let fields: Vec<Type> = (0..size).map(|at| self.cx.field_of(&ty, at)).collect();
        let element = self.cx.union(&fields);
        let length = self.int(Type::I64, i64::try_from(size).unwrap_or_default());
        let made = self.new_array(&element, length, Region::Heap);
        for (at, field) in fields.into_iter().enumerate() {
            let value = self.load_field(tuple, index(at), field);
            let value = self.convert(value, &element, span)?;
            self.push(made, value);
        }
        Ok(made)
    }

    /// The call when the receiver is `function`: of its `toString`, or of `call`, `apply` or `bind`.
    fn call_of_function(&mut self, function: Value, called: &Called<'_, 'm, 'a>) -> Lower<Value> {
        let span = called.arguments.span;
        let given = if called.name == "toString" {
            Some(self.text_of(function, &[], REGION_HEAP, span)?)
        } else {
            self.function_method(called.member, function, called.arguments)?
        };
        let Some(given) = given else { return self.fail(span, "a call of this member of a function") };
        self.convert(given, &called.result, span)
    }

    /// The call of the function of `kind` with `value` as its first argument.
    fn call_of_library(&mut self, value: Value, kind: &Kind, called: &Called<'_, 'm, 'a>) -> Lower<Value> {
        let span = called.arguments.span;
        let Some(symbol) = kind.symbol else {
            let Type::Array(element) = &kind.receiver else { return self.fail(span, "a call of this value") };
            let given = self.array_method(value, element, &called.name, called.arguments)?;
            return self.convert(given, &called.result, span);
        };
        let (function, ty) = self.function_named(symbol, (&kind.given, None), span)?;
        let signature = self.cx.signature_of(ty, span)?;
        let args = self.args_after(Some(value), called.arguments, self.cx.has_rest(ty), &signature.params)?;
        let is_void = signature.ret == Type::Void;
        let given = self.call_op(Op::Call { function, args }, signature.ret);
        let given = if is_void { self.undefined() } else { given };
        self.of_library_as(given, &called.result, span)
    }

    /// `value`, what a function of the library gives, as a `result`. A list of `unknown` that some list seen as an object
    /// gave has the elements that the type of the object says.
    fn of_library_as(&mut self, value: Value, result: &Type, span: Span) -> Lower<Value> {
        let ty = self.ty(value);
        let lists = Type::array(self.cx.unknown());
        let wanted = self.cx.members(result).into_iter().find(|member| matches!(member, Type::Array(_)));
        let Some(wanted) = wanted.filter(|wanted| ty == lists && *wanted != lists) else {
            return self.given_back(value, result, span);
        };
        let Type::Array(element) = &wanted else { return self.convert(value, result, span) };
        let (join, out) = self.join(wanted.clone());
        let (same, other) = (self.body.block(), self.body.block());
        let object = self.cast(value, &Type::Ptr);
        let is_same = Op::ArrayOf { object, element: self.cx.identity(element) };
        let is_same = self.body.emit(is_same, Type::I1);
        self.body.branch(is_same, same, other);
        self.body.go_to(same);
        let kept = self.cast(object, &wanted);
        self.body.jump_with(join, kept);
        self.body.go_to(other);
        let copied = self.copied_as(value, element, span)?;
        self.body.jump_with(join, copied);
        self.body.go_to(join);
        self.convert(out, result, span)
    }

    /// A new array of `element` with the elements of `list`, each one checked.
    fn copied_as(&mut self, list: Value, element: &Type, span: Span) -> Lower<Value> {
        let length = self.length(list);
        let made = self.alloc_beside(Type::array(element.clone()), list);
        let zero = self.int(Type::I64, 0);
        let (head, step, end) = (self.body.block(), self.body.block(), self.body.block());
        let at = self.body.block_param(head, Type::I64);
        self.body.jump_with(head, zero);
        self.body.go_to(head);
        let is_inside = self.compare(IntCond::Slt, at, length);
        self.body.branch(is_inside, step, end);
        self.body.go_to(step);
        let unknown = self.cx.unknown();
        let value = self.element(list, at, &unknown);
        let value = self.given_back(value, element, span)?;
        self.push(made, value);
        let next = self.following(at);
        self.body.jump_with(head, next);
        self.body.go_to(end);
        Ok(made)
    }

    /// The call when the receiver is `object`, of one of the types `receivers` and no value of the library.
    fn call_of_object(&mut self, object: Value, receivers: Vec<TypeId>, called: &Called<'_, 'm, 'a>) -> Lower<Value> {
        let place = Reference::Property { object, receivers, name: called.name.clone() };
        let span = called.member.span;
        let given = self.call_place(&place, span, called.callee, called.arguments, called.ready)?;
        let given = if self.ty(given) == Type::Void { self.undefined() } else { given };
        self.convert(given, &called.result, span)
    }
}
