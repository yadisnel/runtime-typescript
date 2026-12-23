//! Functions, methods and constructors with overloads (009 FR-018). Whoever calls one passes the arguments as the
//! signature that answers for all of its overloads, and that is the function its name stands for: it gives the
//! implementation, a function apart, what its parameters take, and checks what it returns, since TypeScript does not.
//! The call then asks the result whether it is one of the overload that the checker chose. What is none throws
//! `ERR_BAD_CAST` (JD-050).

use rtc_analysis::called::{erased, implementation};
use rtc_analysis::escape::Region;
use rtc_analysis::model::{ClassId, FunctionId, FunctionKind, Model};
use rtc_ir::inst::{BinaryOp, IntCond};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::{Parameter, Signature, Type as Checked, TypeId, well_known};

use crate::class_code::written_constructor;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::function_members::Method;
use crate::functions::{Environment, emit};
use crate::types::is_unit;

/// What the name of the function that answers for the overloads has after the one of their implementation.
const ENTRY: &str = ".@overloads";

/// The name of the function that answers for the overloads that `name` implements.
pub(crate) fn entry_name(name: &str) -> String {
    format!("{name}{ENTRY}")
}

/// The name of the implementation of the overloads that `entry` answers for.
pub(crate) fn implementation_name(entry: &str) -> String {
    entry.strip_suffix(ENTRY).unwrap_or(entry).to_owned()
}

/// Whether the function `id` implements overloads.
pub(crate) fn implements(model: &Model<'_>, id: FunctionId) -> bool {
    let info = &model.functions[id];
    let class = info.class.filter(|_| info.kind == FunctionKind::Constructor);
    implementation(model, id).is_some() || class.is_some_and(|class| constructs_by_overloads(model, class))
}

/// Whether `class` writes a constructor with overloads.
pub(crate) fn constructs_by_overloads(model: &Model<'_>, class: ClassId) -> bool {
    let ast = model.classes[class].as_ref().map(|info| info.ast);
    !model.program.classes[class].overloads.is_empty() && ast.and_then(written_constructor).is_some()
}

/// The parameter at `position` of the signature that answers for overloads.
fn parameter(position: usize, ty: TypeId, rest: bool) -> Parameter {
    Parameter { name: format!("a{position}"), ty, optional: false, rest }
}

/// The function that answers for overloads.
pub(crate) struct Entry<'e> {
    pub name: String,
    pub signature: rtc_ir::Signature,
    /// How many of its parameters go before those of the overloads: `this` and the environment of a class.
    pub before: usize,
    /// The type of the environment of a closure.
    pub env: Option<Type>,
    /// The signature that answers for the overloads.
    pub call: &'e Signature,
    /// The one of the implementation.
    pub own: &'e Signature,
}

impl ModuleCx<'_> {
    /// The signature that answers for all of `calls`: each parameter takes what any of them does, and `undefined` where
    /// one of them has none; from the first rest parameter on, all go in one. The result is one of any of them.
    pub fn joined(&self, calls: &[Signature]) -> Signature {
        if let [only] = calls {
            return only.clone();
        }
        let calls: Vec<Signature> = calls.iter().map(|call| self.with_arguments(call, &[])).collect();
        let result = self.union_of(&calls.iter().map(|call| call.ret).collect::<Vec<_>>());
        let calls: Vec<Vec<Parameter>> = calls.iter().map(|call| self.taken(&call.params)).collect();
        let rest = calls.iter().filter(|params| params.last().is_some_and(|p| p.rest)).map(|params| params.len() - 1);
        let rest = rest.min();
        let plain = rest.unwrap_or_else(|| calls.iter().map(Vec::len).max().unwrap_or_default());
        let mut params = Vec::new();
        for position in 0..plain {
            let given =
                calls.iter().map(|params| params.get(position).map_or(well_known::UNDEFINED, |p| self.given_to(p)));
            let given: Vec<TypeId> = given.collect();
            params.push(parameter(position, self.union_of(&given), false));
        }
        if let Some(rest) = rest {
            let given: Vec<TypeId> =
                calls.iter().flat_map(|params| params.iter().skip(rest)).map(|p| self.given_to(p)).collect();
            let element = self.union_of(&given);
            let list = self.shared.types.borrow_mut().intern(Checked::Array { element, readonly: false });
            params.push(parameter(rest, list, true));
        }
        Signature::new(params, result)
    }

    /// `call` with the types `arguments` for its type parameters, when they are as many, or what stands for each one.
    pub fn with_arguments(&self, call: &Signature, arguments: &[TypeId]) -> Signature {
        if call.type_params.is_empty() {
            return call.clone();
        }
        let types = &mut *self.shared.types.borrow_mut();
        let map = if arguments.len() == call.type_params.len() {
            call.type_params.iter().copied().zip(arguments.iter().copied()).collect()
        } else {
            erased(types, &call.type_params)
        };
        types.substitute_signature(&Signature { type_params: Vec::new(), ..call.clone() }, &map)
    }

    /// The signature of the function at `span` by itself, when it implements overloads, with the type arguments in force.
    pub fn implemented_at(&self, span: Span) -> Option<TypeId> {
        let ty = self.program().implementation_at(self.file, span)?;
        Some(self.instantiated_alone(ty, &self.env))
    }

    /// The signature of the calls of a function whose checker's type is `id`: the one that answers for all when it has
    /// overloads.
    pub fn call_of(&self, id: TypeId) -> Option<Signature> {
        match self.structure(self.concrete(id)) {
            Checked::Object { calls, .. } if !calls.is_empty() => Some(self.joined(&calls)),
            _ => None,
        }
    }

    /// Adds to the module the function that answers for overloads, which calls their implementation.
    pub fn entry(&mut self, entry: Entry<'_>, span: Span) -> Lower<()> {
        let Entry { name, signature, before, env, call, own } = entry;
        let code = implementation_name(&name);
        let ret = self.return_type(own.ret, span)?;
        let env = env.map(|ty| Environment { ty, seen: None, places: Vec::new(), this: None, scope: None });
        emit(self, name, span, &signature, env, |f, params| {
            let (first, given) = params.split_at(before);
            let values = f.for_implementation(given, call, own, span)?;
            let args = f.env.into_iter().chain(first.iter().copied()).chain(values).collect();
            let value = f.call_op(Op::Call { function: code, args }, ret);
            f.answer(value, own.ret, call.ret, span)
        })
    }

    fn union_of(&self, types: &[TypeId]) -> TypeId {
        self.shared.types.borrow_mut().union(types)
    }

    /// The type of what a call passes for `param`, or for each place of a rest parameter.
    fn given_to(&self, param: &Parameter) -> TypeId {
        if param.rest {
            return match self.structure(self.concrete(param.ty)) {
                Checked::Array { element, .. } => element,
                _ => well_known::UNKNOWN,
            };
        }
        if param.optional { self.union_of(&[param.ty, well_known::UNDEFINED]) } else { param.ty }
    }
}

/// The values that a call of overloads passes.
struct Given<'g> {
    values: &'g [Value],
    params: &'g [Parameter],
    /// How many go before the rest parameter.
    plain: usize,
    /// How many every overload asks for.
    required: usize,
}

impl Given<'_> {
    /// The array of the rest parameter, with the type of its elements in the program.
    fn rest(&self) -> Option<(Value, TypeId)> {
        self.values.get(self.plain).copied().zip(self.params.get(self.plain).map(|param| param.ty))
    }
}

impl FunctionCx<'_, '_> {
    /// `value`, of the checker's type `from`, as a `to`; it throws when it is none.
    pub fn as_type(&mut self, value: Value, (from, to): (TypeId, TypeId), span: Span) -> Lower<Value> {
        self.only_if_is(value, (from, to), span)?;
        let target = self.cx.value_type(to, span)?;
        self.told(value, &target, span)
    }

    /// `value`, which is a `target`, as one: an array of a wider element is the array that it was made as.
    fn told(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        if self.fresh.contains_key(&value) {
            return self.convert(value, target, span);
        }
        let source = self.ty(value);
        let members = self.cx.members(&source);
        let has_lists = self.cx.members(target).iter().any(|ty| matches!(ty, Type::Array(_)));
        let is_wider = |f: &Self, ty: &Type| has_lists && matches!(ty, Type::Array(_)) && !f.cx.fits(ty, target);
        if !members.iter().any(|member| is_wider(self, member)) {
            return self.convert(value, target, span);
        }
        if members.len() == 1 {
            return self.member_back(value, target, span);
        }
        self.per_member(value, target, |f, inner, member| {
            if is_wider(f, member) {
                return f.member_back(inner, target, span).map(Some);
            }
            if f.cx.fits(member, target) { f.convert(inner, target, span).map(Some) } else { Ok(None) }
        })
    }

    /// The values that the parameters of the implementation `own` take, from those a call passes as `call`.
    fn for_implementation(
        &mut self,
        values: &[Value],
        call: &Signature,
        own: &Signature,
        span: Span,
    ) -> Lower<Vec<Value>> {
        let plain = call.params.len() - usize::from(call.params.last().is_some_and(|param| param.rest));
        let given = Given { values, params: &call.params, plain, required: self.required(&call.params[..plain]) };
        let mut out = Vec::new();
        for (position, param) in self.cx.taken(&own.params).iter().enumerate() {
            if param.rest {
                out.push(self.rest_of(&given, position, param.ty, span)?);
                continue;
            }
            let to = if param.optional { self.cx.union_of(&[param.ty, well_known::UNDEFINED]) } else { param.ty };
            out.push(match given.values.get(position).filter(|_| position < plain) {
                Some(value) => self.as_type(*value, (given.params[position].ty, to), span)?,
                None => self.taken_from_rest(&given, position, to, span)?,
            });
        }
        Ok(out)
    }

    /// How many of `params` no overload leaves out.
    fn required(&self, params: &[Parameter]) -> usize {
        params.iter().take_while(|p| !self.cx.type_members(p.ty).contains(&well_known::UNDEFINED)).count()
    }

    /// The value for the parameter `position` of the implementation, which the overloads have in their rest parameter.
    fn taken_from_rest(&mut self, given: &Given<'_>, position: usize, to: TypeId, span: Span) -> Lower<Value> {
        let target = self.cx.value_type(to, span)?;
        let Some((list, ty)) = given.rest() else {
            let undefined = self.undefined();
            return self.as_type(undefined, (well_known::UNDEFINED, to), span);
        };
        let Type::Array(element) = self.ty(list) else { return self.fail(span, "this type of a rest parameter") };
        let from = self.cx.element_types(&[ty], 0).first().copied().unwrap_or(well_known::UNKNOWN);
        let (at, length) =
            (self.int(Type::I64, i64::from(crate::ssa::index(position - given.plain))), self.length(list));
        let is_there = self.compare(IntCond::Slt, at, length);
        let (there, missing) = (self.body.block(), self.body.block());
        let (join, out) = self.join(target);
        self.body.branch(is_there, there, missing);
        self.body.go_to(there);
        let value = self.element(list, at, &element);
        let value = self.as_type(value, (from, to), span)?;
        self.body.jump_with(join, value);
        self.body.go_to(missing);
        let undefined = self.undefined();
        let value = self.as_type(undefined, (well_known::UNDEFINED, to), span)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    /// The array of the rest parameter of the implementation, the one at `position` and of type `to`. The last arguments
    /// that are `undefined` where an overload has no parameter are not in it: nothing tells them from none (JD-050).
    fn rest_of(&mut self, given: &Given<'_>, position: usize, to: TypeId, span: Span) -> Lower<Value> {
        let Type::Array(element) = self.cx.value_type(to, span)? else {
            return self.fail(span, "this type of a rest parameter");
        };
        let kept = self.cx.element_types(&[to], 0).first().copied().unwrap_or(well_known::UNKNOWN);
        let none = self.int(Type::I64, 0);
        let out = self.new_array(&element, none, Region::Both);
        let present = self.present_from(given, position);
        for (place, is_there) in (position..given.plain).zip(present) {
            let (add, next) = (self.body.block(), self.body.block());
            self.body.branch(is_there, add, next);
            self.body.go_to(add);
            let value = self.as_type(given.values[place], (given.params[place].ty, kept), span)?;
            self.push(out, value);
            self.body.jump(next);
            self.body.go_to(next);
        }
        let Some((list, ty)) = given.rest() else { return Ok(out) };
        let Type::Array(held) = self.ty(list) else { return self.fail(span, "this type of a rest parameter") };
        let from = self.cx.element_types(&[ty], 0).first().copied().unwrap_or(well_known::UNKNOWN);
        let first = i64::from(crate::ssa::index(position.saturating_sub(given.plain)));
        self.each_index(list, first, |f, at, _, _| {
            let value = f.element(list, at, &held);
            let value = f.as_type(value, (from, kept), span)?;
            f.push(out, value);
            Ok(())
        })?;
        Ok(out)
    }

    /// Whether the call passes each of the values from `position` on: it does when it passes a later one.
    fn present_from(&mut self, given: &Given<'_>, position: usize) -> Vec<Value> {
        let mut later = match given.rest() {
            Some((list, _)) => {
                let (length, none) = (self.length(list), self.int(Type::I64, 0));
                self.compare(IntCond::Sgt, length, none)
            }
            None => self.boolean(false),
        };
        let mut out = Vec::new();
        for place in (position..given.plain).rev() {
            let is_there = if place < given.required {
                self.boolean(true)
            } else {
                let is_none = self.holds(given.values[place], |ty| *ty == Type::Undefined);
                self.not(is_none)
            };
            later = self.binary(BinaryOp::Bor, is_there, later, Type::I1);
            out.push(later);
        }
        out.reverse();
        out
    }

    /// Returns `value`, what the implementation gives as a `from`, as the `to` that the overloads give. Where one of them
    /// gives nothing, a value of none of the others is what that one returns.
    fn answer(&mut self, value: Value, from: TypeId, to: TypeId, span: Span) -> Lower<()> {
        let ret = self.ret.clone();
        if ret == Type::Void {
            return self.leave_with_nothing(span);
        }
        if self.cx.structure(from) == Checked::Never
            || (is_unit(&self.ty(value)) && !self.cx.fits(&Type::Undefined, &ret))
        {
            self.body.end(Op::Unreachable);
            return Ok(());
        }
        let members = self.cx.type_members(to);
        let others: Vec<TypeId> = members.iter().copied().filter(|ty| *ty != well_known::VOID).collect();
        if others.len() == members.len() {
            let value = self.as_type(value, (from, to), span)?;
            return self.return_value(value, span);
        }
        let wanted = self.cx.union_of(&others);
        let (one, other) = (self.body.block(), self.body.block());
        let is_one = self.is_a(value, (from, wanted), span)?;
        self.body.branch(is_one, one, other);
        self.body.go_to(one);
        let target = self.cx.value_type(wanted, span)?;
        let value = self.told(value, &target, span)?;
        self.return_value(value, span)?;
        self.body.go_to(other);
        self.leave_with_nothing(span)
    }

    fn leave_with_nothing(&mut self, span: Span) -> Lower<()> {
        let nothing = self.undefined();
        self.return_value(nothing, span)
    }

    /// The result `value` of the call of `callee`, whose type in the program is `to`: with overloads it is asked whether it
    /// is one, since it may be the result of any of them.
    pub fn of_overload(&mut self, value: Value, callee: &Expr, to: TypeId, span: Span) -> Lower<Value> {
        if self.body.is_dead() || matches!(self.cx.structure(to), Checked::Void | Checked::Never) {
            return Ok(value);
        }
        let ty = match crate::exprs::bare(callee) {
            Expr::Member(member) if Method::of(member).is_some_and(|method| method != Method::Bind) => {
                let object = self.checked(&member.obj)?;
                if self.cx.is_callable(object) { object } else { self.checked(callee)? }
            }
            Expr::OptChain(_) | Expr::SuperProp(_) | Expr::Member(_) | Expr::Ident(_) => self.checked(callee)?,
            callee => self.cx.program().type_of(self.cx.file, callee).map_or(to, |ty| self.cx.concrete(ty)),
        };
        let Some(ty) = self.cx.callable(ty) else { return Ok(value) };
        let Checked::Object { calls, .. } = self.cx.structure(ty) else { return Ok(value) };
        if calls.len() < 2 {
            return Ok(value);
        }
        let from = self.cx.joined(&calls).ret;
        self.as_type(value, (from, to), span)
    }
}
