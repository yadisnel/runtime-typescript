//! Calls of the methods and the accessors of the instances: a direct call where only one function can run, and the
//! vtable where a subclass overrides it. Types are structural, so a receiver may be of several unrelated classes, or an
//! object with a function in a field; the code asks the object then.

use rtc_analysis::compat::may_be_library;
use rtc_analysis::escape::Region;
use rtc_ir::inst::IntCond;
use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::ast::{Expr, SuperPropExpr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Signature as CheckedSignature, TypeId};

use crate::calls::Arguments;
use crate::class_env::ClassRef;
use crate::classes::{Callable, Member};
use crate::context::{FunctionCx, Lower};
use crate::instances::ClassKey;
use crate::integers::is_number;
use crate::iterators::ITERATOR;
use crate::ssa::index;

/// The most functions that a call tells apart by the class of the object. Their names let a caller keep the result in
/// its frame, which a call through the vtable does not.
const MAX_TOLD_APART: usize = 3;

/// The classes whose instances have a member, without those that extend another of them, and whether the receiver may be
/// something else.
#[derive(Clone, Debug)]
pub(crate) struct Holders {
    pub classes: Vec<ClassKey>,
    pub others: bool,
}

impl FunctionCx<'_, '_> {
    /// The classes that `object`, of one of the types `receivers`, may be of and that have the member `member`.
    pub fn holders(&self, object: Value, receivers: &[TypeId], member: Member<'_>) -> Holders {
        let instances = &self.cx.shared.instances;
        let extends = |key: ClassKey, all: &[ClassKey]| instances.ancestry(key)[1..].iter().any(|k| all.contains(k));
        if let Some(class) = self.exact.get(&object).copied() {
            let classes: Vec<ClassKey> = self.cx.owner(class, member).map(|_| class).into_iter().collect();
            return Holders { others: classes.is_empty(), classes };
        }
        if let Some(class) = self.cx.class_of(self.body.type_of(object)) {
            if self.cx.owner(class, member).is_some() {
                return Holders { classes: vec![class], others: false };
            }
            // A subclass may have the optional method that the class only declares.
            let holds = |k: &ClassKey| extends(*k, &[class]) && self.cx.owner(*k, member).is_some();
            let below: Vec<ClassKey> = (0..instances.classes.len()).filter(holds).collect();
            let classes = below.iter().copied().filter(|key| !extends(*key, &below)).collect();
            return Holders { classes, others: true };
        }
        // A list has no class, and an `Iterable` never gets one without its view.
        let is_list = member.name != ITERATOR && self.may_be_list(object, receivers);
        let is_classless = is_list || self.may_be_dynamic(object, receivers);
        let (mut classes, mut others) = (Vec::new(), is_classless || self.cx.may_lack(receivers, member.name));
        for id in self.cx.admitted_with(receivers, member.name).iter() {
            match instances.of_shape(*id).filter(|key| self.cx.owner(*key, member).is_some()) {
                Some(key) => classes.push(key),
                None => others = true,
            }
        }
        Holders { classes: classes.iter().copied().filter(|key| !extends(*key, &classes)).collect(), others }
    }

    /// Lowers `call` for each class of `holders` that `object` can be of, and `other` for the rest, and joins the
    /// results, of type `result`.
    pub fn by_class(
        &mut self,
        object: Value,
        holders: &Holders,
        (result, span): (&Type, Span),
        mut call: impl FnMut(&mut Self, ClassKey) -> Lower<Value>,
        other: impl FnOnce(&mut Self) -> Lower<Value>,
    ) -> Lower<Value> {
        match holders.classes.as_slice() {
            [] => return other(self),
            [only] if !holders.others && self.is_known(object) => return call(self, *only),
            _ => {}
        }
        let (join, out) = self.join(result.clone());
        for class in &holders.classes {
            let Type::Struct(shape) = self.cx.class_type(*class, span)? else { continue };
            let (yes, next) = (self.body.block(), self.body.block());
            let held = self.body.emit(Op::InstanceOf { value: object, shape }, Type::I1);
            self.body.branch(held, yes, next);
            self.body.go_to(yes);
            let value = self.guessed(|f| call(f, *class))?;
            self.body.jump_with(join, value);
            self.body.go_to(next);
        }
        if holders.others {
            let value = other(self)?;
            self.body.jump_with(join, value);
        } else {
            // What the analysis did not see that this may run does not run.
            self.wrong_property("");
            self.body.end(Op::Unreachable);
        }
        self.body.go_to(join);
        Ok(out)
    }

    /// Runs `lower`, which lowers the code for one of the classes, or of the shapes, that an object may be of.
    pub fn guessed<T>(&mut self, lower: impl FnOnce(&mut Self) -> Lower<T>) -> Lower<T> {
        let before = std::mem::replace(&mut self.is_guessed, true);
        let out = lower(self);
        self.is_guessed = before;
        out
    }

    /// Calls the member `member` of `object`, an object of the class `key` or of a class that extends it, and gives its
    /// result as a `result`.
    pub fn invoke(
        &mut self,
        object: Value,
        (key, member): (ClassKey, Member<'_>),
        values: &[Value],
        (result, span): (&Type, Span),
    ) -> Lower<Value> {
        let is_exact = self.exact.contains_key(&object);
        let overriding = if is_exact { Vec::new() } else { self.overriding(key, member) };
        let is_told = self.tells_apart((key, member), &overriding, values, (result, span))?;
        let slot = if is_told { None } else { self.slot_of(key, member) };
        let ty = self.cx.class_type(key, span)?;
        let slot = slot.map(|slot| (slot, self.slot_signature(&ty, slot)));
        let leaves_out = match &slot {
            Some((_, signature)) => {
                let owner = self.cx.owner(key, member).unwrap_or(key);
                let classes: Vec<ClassKey> = overriding.iter().copied().chain([owner]).collect();
                self.leaves_out(values, &signature.params[1..], (&classes, member), span)?
            }
            None => false,
        };
        if let Some((slot, signature)) = slot.filter(|_| !leaves_out) {
            let object = self.cast(object, &ty);
            let types = self.cx.member(key, member, span)?.types;
            let taken = Signature::new(signature.params[1..].to_vec(), Type::Void).with_rest(signature.rest);
            let args = self.placed((values, member.rest), &taken, span)?;
            let args = self.passed_as(&args, (&taken.params, &types), span)?;
            let value = self.call_op(Op::CallVirtual { object, slot, args }, signature.ret);
            return self.given_back(value, result, span);
        }
        self.by_override(object, &overriding, (key, member), (result, span), |f, owner| {
            let method = f.cx.member(owner, member, span)?;
            if !method.is_live {
                // Nothing that the analysis saw calls it.
                f.wrong_property(member.name);
                return Ok(f.never(result.clone()));
            }
            if !overriding.is_empty() && f.moves_other_list((owner, member), values, (result, span))? {
                let shown = f.cx.instance(owner).name.clone();
                f.is_no(&shown);
                return Ok(f.never(result.clone()));
            }
            let object = f.cast(object, &method.signature.params[0]);
            let taken = Signature::new(method.own_params().to_vec(), Type::Void).with_rest(method.rest);
            let args = f.placed((values, member.rest), &taken, span)?;
            let args = f.passed_as(&args, (&taken.params, &method.types), span)?;
            let args = [object].into_iter().chain(args).collect();
            let value = f.call_op(Op::Call { function: method.name, args }, method.signature.ret);
            f.given_back(value, result, span)
        })
    }

    /// Whether a call of `member` of an object of the class `key` names the functions it may run: that of `key` and those
    /// of the classes `overriding`, when they are few and each one takes `values` as they are.
    fn tells_apart(
        &mut self,
        (key, member): (ClassKey, Member<'_>),
        overriding: &[ClassKey],
        values: &[Value],
        (result, span): (&Type, Span),
    ) -> Lower<bool> {
        if overriding.is_empty() {
            return Ok(true);
        }
        if overriding.len() + usize::from(self.runs(key, member, span)?) > MAX_TOLD_APART {
            return Ok(false);
        }
        for class in overriding {
            if self.moves_other_list((*class, member), values, (result, span))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether some object runs the `member` that the class `key` has: none does when it is abstract.
    fn runs(&mut self, key: ClassKey, member: Member<'_>, span: Span) -> Lower<bool> {
        let owner = self.cx.owner(key, member).unwrap_or(key);
        Ok(self.cx.member(owner, member, span)?.is_live)
    }

    /// Whether the slot of a method, whose own parameters are `params`, has no room for one of `values` that the method of
    /// one of `classes` takes: a subclass may add parameters to a method, or widen them.
    fn leaves_out(
        &mut self,
        values: &[Value],
        params: &[Type],
        (classes, member): (&[ClassKey], Member<'_>),
        span: Span,
    ) -> Lower<bool> {
        let given: Vec<Vec<Type>> = values.iter().map(|value| self.cx.members(&self.ty(*value))).collect();
        let takes = |f: &Self, params: &[Type], at: usize| {
            params.get(at).is_some_and(|ty| given[at].iter().all(|member| f.cx.fits(member, ty)))
        };
        let out: Vec<usize> = (0..given.len()).filter(|at| !takes(self, params, *at)).collect();
        for class in classes.iter().filter(|_| !out.is_empty()) {
            let method = self.cx.member(*class, member, span)?;
            if out.iter().any(|at| takes(self, method.own_params(), *at)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether an object of the class `key` cannot be the one this call is of. Its method gives no promise where one is
    /// asked for, or would call one of `values` with what that function never takes. Or it takes one of `values`, or
    /// gives a `result`, as an array or an `Iterable` whose elements are held in another way: `number[]` where the type
    /// of the object says `(number | undefined)[]`. Neither can be read as the other. The same goes for an object of a
    /// class with other type arguments, whose method takes other numbers, other objects or functions of them.
    pub fn moves_other_list(
        &mut self,
        (key, member): (ClassKey, Member<'_>),
        values: &[Value],
        (result, span): (&Type, Span),
    ) -> Lower<bool> {
        let owner = self.cx.owner(key, member).unwrap_or(key);
        let method = self.cx.member(owner, member, span)?;
        let is_other = |from: &Type, to: &Type| {
            (matches!(from, Type::Array(_)) || self.cx.out.is_iterable(from)) && !self.cx.fits(from, to)
        };
        let is_apart = |from: &Type, to: &Type| {
            let is_told = |member: &Type| matches!(member, Type::Struct(_) | Type::Closure(_)) || is_number(member);
            // An object is no promise: an iterator that gives its steps at once is not one that gives promises of them.
            let is_told = |member: &Type| is_told(member) || self.wants_promise(to) && *member == Type::Ptr;
            let members = self.cx.members(from);
            !members.is_empty() && members.iter().all(|member| is_told(member) && !self.cx.fits(member, to))
        };
        let is_other = |from: &Type, to: &Type| is_other(from, to) || is_apart(from, to);
        // With a rest parameter at another place, each argument is asked for its type when it is moved.
        let is_even = member.rest == method.rest && (!method.rest || values.len() == method.own_params().len());
        // Nor is what is not a promise ever one.
        if self.wants_promise(result) && !self.cx.members(&method.signature.ret).iter().any(may_be_promise) {
            return Ok(true);
        }
        let calls = |value: &Value, param: &Type| match (self.ty(*value), self.cx.closure_in(param)) {
            // Nobody calls what is `unknown`, as the `S` of the `delete<S>` of a set when the call does not tell it.
            _ if self.cx.is_unknown(param) => true,
            (Type::Closure(given), Some(called)) => {
                // A method with a parameter of type `never` calls it with nothing: it has no value for it.
                let is_taken = |a: &Type, b: &Type| *a == Type::Undefined || self.meets(a, b);
                (0..called.params.len().min(given.params.len()))
                    .all(|at| called.argument(at).zip(given.argument(at)).is_none_or(|(a, b)| is_taken(a, b)))
            }
            _ => true,
        };
        if is_even && !values.iter().zip(method.own_params()).all(|(value, param)| calls(value, param)) {
            return Ok(true);
        }
        let takes =
            is_even && values.iter().zip(method.own_params()).any(|(value, param)| is_other(&self.ty(*value), param));
        let gives = *result != Type::Undefined && is_other(&method.signature.ret, result);
        Ok(takes || gives || self.gives_no_list(&method, result))
    }

    /// Whether the getter `member` of the class `key`, one of several that a read of a `result` may be of, only gives
    /// primitives that no `result` is. The object is then of another class: the step of an iterator, whose `done` may be
    /// missing, is not an object with a `value` of another type.
    pub fn gives_another(
        &mut self,
        (key, member): (ClassKey, Member<'_>),
        holders: &Holders,
        (result, span): (&Type, Span),
    ) -> Lower<bool> {
        if holders.classes.len() == 1 && !holders.others {
            return Ok(false);
        }
        let owner = self.cx.owner(key, member).unwrap_or(key);
        let given = self.cx.member(owner, member, span)?.signature.ret;
        let is_apart = |one: &Type| {
            let is_primitive = is_number(one)
                || matches!(one, Type::I1 | Type::Str | Type::BigInt | Type::Symbol | Type::Undefined | Type::Null);
            is_primitive && !self.cx.fits(one, result)
        };
        let members = self.cx.members(&given);
        Ok(!members.is_empty() && members.iter().all(is_apart))
    }

    /// Whether the method of the class `key` never gives a `result`.
    fn gives_other_kind(
        &mut self,
        (key, member): (ClassKey, Member<'_>),
        (result, span): (&Type, Span),
    ) -> Lower<bool> {
        let owner = self.cx.owner(key, member).unwrap_or(key);
        let given = self.cx.member(owner, member, span)?.signature.ret;
        Ok(self.cx.never_gives(&given, result))
    }

    /// Whether a value of type `ty` is a promise when there is one: an optional call may give none.
    fn wants_promise(&self, ty: &Type) -> bool {
        let members = self.cx.members(ty);
        let is_promise = |member: &Type| matches!(member, Type::Promise(_));
        members.iter().any(is_promise)
            && members.iter().all(|m| is_promise(m) || matches!(m, Type::Undefined | Type::Null))
    }

    /// Whether the method of the class `key` takes one of `values`, an array, as one whose elements are held in another
    /// way, or gives what is no list where the program reads one, as `Headers` does for an interface whose `get` gives an
    /// array. The class is the only one that the object can be of, and the type that the program sees it with is another.
    fn takes_other_list(
        &mut self,
        (key, member): (ClassKey, Member<'_>),
        values: &[Value],
        (result, span): (&Type, Span),
    ) -> Lower<bool> {
        let owner = self.cx.owner(key, member).unwrap_or(key);
        let method = self.cx.member(owner, member, span)?;
        let is_other = |value: &Value, param: &Type| {
            let given = self.ty(*value);
            matches!(given, Type::Array(_)) && !self.cx.fits(&given, param)
        };
        let is_fixed = !member.rest && !method.rest;
        let takes = is_fixed && values.iter().zip(method.own_params()).any(|(value, param)| is_other(value, param));
        Ok(takes || self.gives_no_list(&method, result))
    }

    /// Whether a value of type `from` may be one of type `to`: false for a number and an object, or for an object and a
    /// tuple.
    fn meets(&self, from: &Type, to: &Type) -> bool {
        let family = |ty: &Type| match ty {
            Type::Closure(_) => Some(Family::Function),
            Type::Struct(shape) if self.is_tuple(*shape) => Some(Family::Tuple),
            ty if ty.is_object() => Some(Family::Object),
            ty if is_number(ty) => Some(Family::Number),
            _ => None,
        };
        // No tuple is told from the other objects when the program runs.
        let may_be = |a: &Type, b: &Type| {
            let is_same = family(a).is_some_and(|found| family(b) == Some(found));
            self.cx.fits(a, b) || is_same || (family(b) != Some(Family::Tuple) && self.cx.fits(b, a))
        };
        let to = self.cx.members(to);
        self.cx.members(from).iter().any(|a| to.iter().any(|b| may_be(a, b)))
    }

    /// The result `value` of a call as a `result`; `undefined` when nothing uses it.
    pub fn given_back(&mut self, value: Value, result: &Type, span: Span) -> Lower<Value> {
        if *result == Type::Undefined {
            return Ok(self.undefined());
        }
        if self.ty(value) == Type::Undefined && !self.cx.fits(&Type::Undefined, result) {
            // The method never returns: it has no value where one is asked for.
            return Ok(self.unforeseen_value(result));
        }
        // A method with overloads gives what any of them does.
        let value = self.taken(value, result, true);
        self.convert(value, result, span)
    }

    /// Lowers `each` for the class whose member `member` `object` has: one of `overriding`, which goes from the classes
    /// furthest from `key` to it, or the one `key` has. When no object runs that one, an object that is of none of the
    /// other classes is of the last one.
    fn by_override(
        &mut self,
        object: Value,
        overriding: &[ClassKey],
        (key, member): (ClassKey, Member<'_>),
        (result, span): (&Type, Span),
        mut each: impl FnMut(&mut Self, ClassKey) -> Lower<Value>,
    ) -> Lower<Value> {
        let owner = self.cx.owner(key, member).unwrap_or(key);
        let Some((nearest, further)) = overriding.split_last() else { return each(self, owner) };
        let (last, told) = if self.runs(key, member, span)? { (owner, overriding) } else { (*nearest, further) };
        if told.is_empty() {
            return each(self, last);
        }
        let (join, out) = self.join(result.clone());
        for class in told {
            let Type::Struct(shape) = self.cx.class_type(*class, span)? else { continue };
            let (yes, next) = (self.body.block(), self.body.block());
            let held = self.body.emit(Op::InstanceOf { value: object, shape }, Type::I1);
            self.body.branch(held, yes, next);
            self.body.go_to(yes);
            let value = self.guessed(|f| each(f, *class))?;
            self.body.jump_with(join, value);
            self.body.go_to(next);
        }
        let value = self.guessed(|f| each(f, last))?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    fn slot_signature(&self, ty: &Type, slot: u32) -> Signature {
        let Type::Struct(shape) = ty else { return Signature::new(vec![Type::Ptr], Type::Void) };
        let vtable = self.cx.out.shapes[*shape as usize].vtable.unwrap_or_default();
        self.cx.out.vtables[vtable as usize].slots[slot as usize].signature.clone()
    }

    /// The classes that extend `key` and have a `member` of their own, those further from it first.
    pub fn overriding(&self, key: ClassKey, member: Member<'_>) -> Vec<ClassKey> {
        let instances = &self.cx.shared.instances;
        let own = |k: &ClassKey| self.cx.owner(*k, member) == Some(*k);
        let mut out: Vec<ClassKey> = instances.below(key).iter().copied().filter(own).collect();
        out.sort_by_key(|k| std::cmp::Reverse(instances.line(*k).count()));
        out
    }

    /// The slot of `member` in the vtable of the class `key`.
    fn slot_of(&self, key: ClassKey, member: Member<'_>) -> Option<u32> {
        let members = self.cx.slot_members(key);
        members.iter().position(|(_, name, kind)| name == member.name && *kind == member.kind).map(index)
    }

    /// `values` as the parameters `params` take them: a function may have fewer than the type it is called through, or
    /// optional ones that type does not have. TypeScript lets the parameters of a method be narrower than those of the
    /// type it is called through: an argument that the method does not take throws.
    pub fn passed(&mut self, values: &[Value], params: &[Type], span: Span) -> Lower<Vec<Value>> {
        self.passed_as(values, (params, &[]), span)
    }

    /// The same for a function whose parameters have the checker's types `types`, when they are known.
    fn passed_as(&mut self, values: &[Value], (params, types): (&[Type], &[TypeId]), span: Span) -> Lower<Vec<Value>> {
        let mut out = Vec::new();
        for (position, ty) in params.iter().enumerate() {
            let value = match values.get(position) {
                Some(value) => *value,
                None => self.undefined(),
            };
            let is_missing = position >= values.len();
            out.push(match ty {
                // What takes no argument for a parameter that is an array has a rest there.
                Type::Array(element) if is_missing => {
                    let none = self.int(Type::I64, 0);
                    self.new_array(element, none, Region::Both)
                }
                ty => {
                    let known = types.get(position);
                    let takes_lists = known.is_none_or(|ty| may_be_library(&self.cx.shared.types.borrow(), *ty));
                    let value = self.taken(value, ty, takes_lists);
                    self.convert(value, ty, span)?
                }
            });
        }
        Ok(out)
    }

    /// The call of the method `name` of `object`, which some of its classes have. `ready` takes the function in the
    /// field of an object that has none, and goes on when the call has a `?.` and the field is empty.
    pub fn call_method(
        &mut self,
        (object, receivers, name): (Value, &[TypeId], &str),
        holders: &Holders,
        callee: &Expr,
        arguments: &Arguments<'_>,
        ready: impl Fn(&mut Self, Value) -> Lower<Value>,
    ) -> Lower<Value> {
        let span = arguments.span;
        let ty = self.type_of_method((receivers, name), callee, span)?;
        let Some(ty) = self.cx.callable(ty) else { return self.fail(callee.span(), "a call of this value") };
        let given = self.cx.given(span);
        let ty = self.cx.called_with(ty, &given, span);
        let whole = self.cx.signature_of(ty, span)?;
        let signature = whole.without_receiver();
        let result = if signature.ret == Type::Void { Type::Undefined } else { signature.ret.clone() };
        let closure = Type::Closure(Box::new(whole.clone()));
        // The function in the field is read before the arguments run.
        let held = if holders.others {
            Some(self.held_function((object, receivers, name), holders, (&closure, span), ready)?)
        } else {
            None
        };
        let rest = self.cx.has_rest(ty);
        let values = self.args(arguments, rest, &signature.params)?;
        let through = self.cx.chosen(callee, span);
        let member = Member { args: &given, called: through.as_ref(), rest, ..Member::method(name) };
        self.by_class(
            object,
            holders,
            (&result, span),
            |f, key| {
                let is_one = holders.classes.len() == 1 && !holders.others;
                let is_other = if !is_one && f.gives_other_kind((key, member), (&result, span))? {
                    true
                } else if holders.classes.len() > 1 {
                    f.moves_other_list((key, member), &values, (&result, span))?
                } else {
                    f.takes_other_list((key, member), &values, (&result, span))?
                };
                if is_other || f.cx.takes_other_keys(key, member) {
                    return Ok(f.fail_cast(receivers[0], &result));
                }
                f.invoke(object, (key, member), &values, (&result, span))
            },
            |f| {
                let Some(held) = held else { return Ok(f.unforeseen_value(&result)) };
                let held = f.convert(held, &closure, span)?;
                let args = f.after_receiver(Some(object), &whole, values.clone(), span)?;
                Ok(f.call_op(Op::CallIndirect { closure: held, args }, signature.ret.clone()))
            },
        )
    }

    /// The function, of the type `closure`, in the field `name` of `object`; `undefined` when its class has the method.
    fn held_function(
        &mut self,
        (object, receivers, name): (Value, &[TypeId], &str),
        holders: &Holders,
        (closure, span): (&Type, Span),
        ready: impl Fn(&mut Self, Value) -> Lower<Value>,
    ) -> Lower<Value> {
        let maybe = self.cx.union(&[closure.clone(), Type::Undefined]);
        let absent = |f: &mut Self, _| {
            let undefined = f.undefined();
            f.convert(undefined, &maybe, span)
        };
        self.by_class(object, holders, (&maybe, span), absent, |f| {
            let property = f.property_type(receivers, name, span)?.unwrap_or_else(|| closure.clone());
            let value = f.read_field(object, receivers, name, (&property, span))?;
            let value = ready(f, value)?;
            let value = f.present(value, span)?;
            f.convert(value, &maybe, span)
        })
    }

    /// The type of the member `name` of the types `receivers` in the call of `callee` at `span`: its own when it is one,
    /// although the call may also be of a value of the library, and else the signature that answers for all of them.
    fn type_of_method(&self, (receivers, name): (&[TypeId], &str), callee: &Expr, span: Span) -> Lower<TypeId> {
        let Some(joined) = self.cx.program().union_signature(self.cx.file, span) else { return self.checked(callee) };
        let mut own = self.cx.properties(receivers, name).into_iter().map(|property| property.ty);
        let first = own.next().filter(|first| own.all(|ty| ty == *first));
        Ok(first.unwrap_or(joined))
    }

    /// The name `super.name` writes.
    fn super_name(&self, prop: &SuperPropExpr) -> Lower<String> {
        let name = self.cx.shared.model.super_name(self.cx.file, &prop.prop);
        name.map_or_else(|| self.fail(prop.span, "a computed member"), Ok)
    }

    /// `super.name(…)` through the signature `called`: the method of the superclass, whatever the class of the object is.
    pub fn call_super(
        &mut self,
        prop: &SuperPropExpr,
        called: Option<&CheckedSignature>,
        arguments: &Arguments<'_>,
    ) -> Lower<Value> {
        let name = self.super_name(prop)?;
        let (base, is_static) = self.super_class(prop.span)?;
        if is_static {
            let this = self.static_this(base);
            let member = Member { called, ..Member::method(&name) };
            let value = self.call_static(this, base.class, member, arguments)?;
            return value.map_or_else(|| self.fail(prop.span, "a call of this value"), Ok);
        }
        let types = self.cx.given(arguments.span);
        let member = Member { args: &types, called, ..Member::method(&name) };
        let method = self.super_function(member, prop.span)?;
        let Some((method, this)) = method else { return self.fail(prop.span, "a call of this value") };
        let args = self.args(arguments, method.rest, method.own_params())?;
        let args = [this].into_iter().chain(args).collect();
        Ok(self.call_op(Op::Call { function: method.name, args }, method.signature.ret))
    }

    /// What `this` is in a static member whose superclass is `base`.
    fn static_this(&mut self, base: ClassRef) -> ClassRef {
        let environment = self.this_object();
        self.scope.map_or(base, |scope| ClassRef { class: scope.class, environment })
    }

    /// The function `member` of the superclass, and the object of this function as it takes it.
    fn super_function(&mut self, member: Member<'_>, span: Span) -> Lower<Option<(Callable, Value)>> {
        let base = self.scope.and_then(|s| s.key).and_then(|key| self.cx.instance(key).base);
        let owner = base.and_then(|base| self.cx.owner(base, member));
        let (Some(owner), Some(this)) = (owner, self.this_object()) else { return Ok(None) };
        let method = self.cx.member(owner, member, span)?;
        let this = self.cast(this, &method.signature.params[0]);
        Ok(Some((method, this)))
    }

    /// `super.name`: a getter, a static field or a method as a value.
    pub fn super_member(&mut self, prop: &SuperPropExpr) -> Lower<Value> {
        let name = self.super_name(prop)?;
        let (base, is_static) = self.super_class(prop.span)?;
        if is_static {
            return self.read_static(base, &name, prop.span);
        }
        if let Some((getter, this)) = self.super_function(Member::getter(&name), prop.span)? {
            return Ok(self.call_op(Op::Call { function: getter.name, args: vec![this] }, getter.signature.ret));
        }
        let base = self.scope.and_then(|s| s.key).and_then(|key| self.cx.instance(key).base);
        let owner = base.and_then(|base| self.cx.owner(base, Member::method(&name)));
        let (Some(owner), Some(this)) = (owner, self.this_object()) else {
            return self.fail(prop.span, format!("the member `{name}`"));
        };
        self.method_closure(this, owner, &name, prop.span)
    }

    /// `super.name = value`: the setter of the superclass, on the object of this function, or its static member.
    pub fn write_super(&mut self, prop: &SuperPropExpr, value: Value) -> Lower<()> {
        let name = self.super_name(prop)?;
        let (base, is_static) = self.super_class(prop.span)?;
        if is_static {
            return self.write_static(base, &name, value, prop.span);
        }
        let Some((setter, this)) = self.super_function(Member::setter(&name), prop.span)? else {
            return self.fail(prop.span, format!("a write of the member `{name}`"));
        };
        let args = self.passed(&[value], setter.own_params(), prop.span)?;
        let args = [this].into_iter().chain(args).collect();
        self.call_op(Op::Call { function: setter.name, args }, setter.signature.ret);
        Ok(())
    }

    /// The method `name` of `object`, which some of its classes have, as a value of type `ty`.
    pub fn method_value(
        &mut self,
        (object, receivers, name): (Value, &[TypeId], &str),
        holders: &Holders,
        (ty, span): (&Type, Span),
    ) -> Lower<Value> {
        self.by_class(
            object,
            holders,
            (ty, span),
            |f, key| {
                let given = f.cx.given(span);
                let member = Member { args: &given, ..Member::method(name) };
                let overriding = f.overriding(key, member);
                f.by_override(object, &overriding, (key, member), (ty, span), |f, owner| {
                    let value = f.method_closure(object, owner, name, span)?;
                    let method = f.ty(value);
                    let is_function = |member: &Type| matches!(member, Type::Closure(_));
                    if !f.cx.fits(&method, ty) && !f.cx.members(ty).iter().any(is_function) {
                        // An object of another member of a union, which the test before this read leaves out.
                        f.wrong_property(name);
                        return Ok(f.never(ty.clone()));
                    }
                    f.convert(value, ty, span)
                })
            },
            |f| f.read_field(object, receivers, name, (ty, span)),
        )
    }

    /// The method `name` that the class `key` declares as a value: a function without `this`, as JavaScript gives it,
    /// until `call`, `apply` or `bind` puts an object in its environment.
    /// `object` is one of the class, whose environment the method may need.
    fn method_closure(&mut self, object: Value, key: ClassKey, name: &str, span: Span) -> Lower<Value> {
        let given = self.cx.given(span);
        let method = self.cx.member(key, Member { args: &given, ..Member::method(name) }, span)?;
        let class = self.cx.instance(key).class;
        let info = self.cx.shared.model.method(class, name, rtc_analysis::model::FunctionKind::Method, false);
        let throws = info.and_then(|m| m.function).is_some_and(|id| self.cx.shared.model.uses_this(id));
        let signature =
            Signature::new(method.own_params().to_vec(), method.signature.ret.clone()).with_rest(method.rest);
        if !method.is_live {
            return Ok(self.unforeseen_value(&Type::Closure(Box::new(signature))));
        }
        let environment = if self.cx.is_local_class(class) && !throws {
            let object = self.cast(object, &method.signature.params[0]);
            Some(self.environment_of_object(object, class))
        } else {
            None
        };
        let Callable { name, signature: own, .. } = method;
        let is_local = environment.is_some();
        self.closure_of(format!("{name}.@value"), (signature, environment), span, |f, params| {
            if throws {
                let this = f.given_receiver(&own.params[0], span)?;
                let args = [this].into_iter().chain(params.iter().copied()).collect();
                let value = f.call_op(Op::Call { function: name, args }, own.ret);
                return f.return_value(value, span);
            }
            // The method reads nothing of its object but the environment of its class.
            let this = f.alloc(own.params[0].clone(), Region::Heap);
            if let Some(environment) = f.env.filter(|_| is_local) {
                f.keep_environment(this, class, environment);
            }
            let args = [this].into_iter().chain(params.iter().copied()).collect();
            let value = f.call_op(Op::Call { function: name, args }, own.ret);
            f.return_value(value, span)
        })
    }

    /// The object in the environment of a method read as a value, of the type `class`: without one, or with one of
    /// another class, the method throws, since it reads `this`.
    fn given_receiver(&mut self, class: &Type, span: Span) -> Lower<Value> {
        let (Some(object), Type::Struct(shape)) = (self.env, class) else {
            return self.fail(span, "a method without an object");
        };
        let null = self.body.emit(Op::Null, Type::Null);
        let null = self.cast(null, &Type::Ptr);
        let is_none = self.compare(IntCond::Eq, object, null);
        let (none, some) = (self.body.block(), self.body.block());
        self.body.branch(is_none, none, some);
        self.body.go_to(none);
        self.no_receiver();
        self.body.go_to(some);
        Ok(self.body.emit(Op::CheckedCast { value: object, shape: *shape }, class.clone()))
    }

    /// The code of a method called without an object, which reads `this`.
    pub fn no_receiver(&mut self) {
        self.call_runtime("rt_null_assertion_fail", Vec::new());
        self.body.end(Op::Unreachable);
    }
}

/// Whether a value of type `ty` may be a promise.
fn may_be_promise(ty: &Type) -> bool {
    matches!(ty, Type::Promise(_) | Type::Undefined | Type::Void)
}

/// What a value is, for the types that one representation or another may have.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Function,
    Tuple,
    Object,
    Number,
}
