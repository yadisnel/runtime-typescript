//! Calls of the methods and the accessors of the instances: a direct call where only one function can run, and the
//! vtable where a subclass overrides it. Types are structural, so a receiver may be of several unrelated classes, or an
//! object with a function in a field; the code asks the object then.

use rtc_analysis::compat::admits;
use rtc_analysis::model::{ClassId, FunctionKind};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{Expr, SuperProp, SuperPropExpr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::TypeId;

use crate::calls::Arguments;
use crate::classes::{Member, callable};
use crate::context::{FunctionCx, Lower};
use crate::ssa::index;

/// The classes whose instances have a member, without those that extend another of them, and whether the receiver may be
/// something else.
#[derive(Clone, Debug)]
pub(crate) struct Holders {
    pub classes: Vec<ClassId>,
    others: bool,
}

impl FunctionCx<'_, '_> {
    /// The classes that `object`, of one of the types `receivers`, may be of and that have the member `member`.
    pub fn holders(&self, object: Value, receivers: &[TypeId], member: Member<'_>) -> Holders {
        if let Some(class) = self.cx.class_of(self.body.type_of(object)) {
            let has = self.cx.owner(class, member, false).is_some();
            return Holders { classes: has.then_some(class).into_iter().collect(), others: !has };
        }
        let objects = &self.cx.shared.objects;
        let admitted: Vec<_> = receivers.iter().map(|r| admits(&objects.types, *r)).collect();
        let (mut classes, mut others) = (Vec::new(), false);
        for shape in objects.all().iter().filter(|s| admitted.iter().any(|a| a.object(&s.properties))) {
            match shape.class.filter(|class| self.cx.owner(*class, member, false).is_some()) {
                Some(class) => classes.push(class),
                None => others = true,
            }
        }
        let extends = |class: &ClassId| {
            let ancestry = self.cx.shared.model.ancestry(*class);
            ancestry[1..].iter().any(|ancestor| classes.contains(ancestor))
        };
        Holders { classes: classes.iter().copied().filter(|c| !extends(c)).collect(), others }
    }

    /// Lowers `call` for each class of `holders` that `object` can be of, and `other` for the rest, and joins the
    /// results, of type `result`.
    pub fn by_class(
        &mut self,
        object: Value,
        holders: &Holders,
        (result, span): (&Type, Span),
        mut call: impl FnMut(&mut Self, ClassId) -> Lower<Value>,
        other: impl FnOnce(&mut Self) -> Lower<Value>,
    ) -> Lower<Value> {
        match holders.classes.as_slice() {
            [] => return other(self),
            [only] if !holders.others => return call(self, *only),
            _ => {}
        }
        let (join, out) = self.join(result.clone());
        for class in &holders.classes {
            let Type::Struct(shape) = self.cx.class_type(*class, span)? else { continue };
            let (yes, next) = (self.body.block(), self.body.block());
            let held = self.body.emit(Op::InstanceOf { value: object, shape }, Type::I1);
            self.body.branch(held, yes, next);
            self.body.go_to(yes);
            let value = call(self, *class)?;
            self.body.jump_with(join, value);
            self.body.go_to(next);
        }
        if holders.others {
            let value = other(self)?;
            self.body.jump_with(join, value);
        } else {
            self.body.end(Op::Unreachable);
        }
        self.body.go_to(join);
        Ok(out)
    }

    /// Calls the member `member` of `object`, an instance of `class` or of a class that extends it, and gives its
    /// result as a `result`.
    pub fn invoke(
        &mut self,
        object: Value,
        (class, member): (ClassId, Member<'_>),
        values: &[Value],
        (result, span): (&Type, Span),
    ) -> Lower<Value> {
        let value = if let Some(slot) = self.overridden(class, member) {
            let ty = self.cx.class_type(class, span)?;
            let object = self.cast(object, &ty);
            let signature = self.slot_signature(&ty, slot);
            let args = self.passed(values, &signature.params[1..], span)?;
            self.call_op(Op::CallVirtual { object, slot, args }, signature.ret)
        } else {
            let owner = self.cx.owner(class, member, false).unwrap_or(class);
            let method = self.cx.member(owner, member, false, span)?;
            let object = self.cast(object, &method.signature.params[0]);
            let args = self.passed(values, &method.signature.params[1..], span)?;
            let args = [object].into_iter().chain(args).collect();
            self.call_op(Op::Call { function: method.name, args }, method.signature.ret)
        };
        if *result == Type::Undefined { Ok(self.undefined()) } else { self.convert(value, result, span) }
    }

    fn slot_signature(&self, ty: &Type, slot: u32) -> rtc_ir::Signature {
        let Type::Struct(shape) = ty else { return rtc_ir::Signature { params: vec![Type::Ptr], ret: Type::Void } };
        let vtable = self.cx.out.shapes[*shape as usize].vtable.unwrap_or_default();
        self.cx.out.vtables[vtable as usize].slots[slot as usize].signature.clone()
    }

    /// The slot of `member` in the vtable of `class`, when a class that extends it has another function for it.
    fn overridden(&self, class: ClassId, member: Member<'_>) -> Option<u32> {
        let model = self.cx.shared.model;
        let own = |c: ClassId| self.cx.owner(c, member, false) == Some(c);
        let extends = |c: ClassId| c != class && model.ancestry(c).contains(&class);
        if !(0..model.classes.len()).any(|c| extends(c) && own(c)) {
            return None;
        }
        let members = self.cx.slot_members(class);
        members.iter().position(|(_, name, kind)| (name.as_str(), *kind) == member).map(index)
    }

    /// `values` as the parameters `params` take them: a function may have fewer than the type it is called through, or
    /// optional ones that type does not have.
    pub fn passed(&mut self, values: &[Value], params: &[Type], span: Span) -> Lower<Vec<Value>> {
        let mut out = Vec::new();
        for (position, ty) in params.iter().enumerate() {
            let value = match values.get(position) {
                Some(value) => *value,
                None => self.undefined(),
            };
            out.push(self.convert(value, ty, span)?);
        }
        Ok(out)
    }

    /// The call of the method `name` of `object`, which some of its classes have.
    pub fn call_method(
        &mut self,
        (object, receivers, name): (Value, &[TypeId], &str),
        holders: &Holders,
        callee: &Expr,
        arguments: &Arguments<'_>,
    ) -> Lower<Value> {
        let span = arguments.span;
        let ty = self.checked(callee)?;
        let Some(ty) = callable(self.cx.types(), ty) else { return self.fail(callee.span(), "a call of this value") };
        let signature = self.cx.signature_of(ty, span)?;
        let result = if signature.ret == Type::Void { Type::Undefined } else { signature.ret.clone() };
        let closure = Type::Closure(Box::new(signature.clone()));
        // The function in the field is read before the arguments run.
        let held = if holders.others {
            let maybe = self.cx.union(&[closure.clone(), Type::Undefined]);
            let absent = |f: &mut Self, _| {
                let undefined = f.undefined();
                f.convert(undefined, &maybe, span)
            };
            Some(self.by_class(object, holders, (&maybe, span), absent, |f| {
                let property = f.property_type(receivers, name, span)?.unwrap_or_else(|| closure.clone());
                let value = f.read_field(object, receivers, name, (&property, span))?;
                f.convert(value, &maybe, span)
            })?)
        } else {
            None
        };
        let rest = self.cx.has_rest(ty);
        let values = self.args(arguments, rest, &signature.params)?;
        let member = (name, FunctionKind::Method);
        self.by_class(
            object,
            holders,
            (&result, span),
            |f, class| f.invoke(object, (class, member), &values, (&result, span)),
            |f| {
                let Some(held) = held else { return Ok(f.never(result.clone())) };
                let held = f.convert(held, &closure, span)?;
                Ok(f.call_op(Op::CallIndirect { closure: held, args: values.clone() }, signature.ret.clone()))
            },
        )
    }

    /// The name `super.name` writes.
    fn super_name(&self, prop: &SuperPropExpr) -> Lower<String> {
        let name = match &prop.prop {
            SuperProp::Ident(name) => Some(name.sym.to_string()),
            SuperProp::Computed(_) => rtc_analysis::model::super_name(&prop.prop),
        };
        name.map_or_else(|| self.fail(prop.span, "a computed member"), Ok)
    }

    /// `super.name(…)`: the method of the superclass, whatever the class of the instance is.
    pub fn call_super(&mut self, prop: &SuperPropExpr, arguments: &Arguments<'_>) -> Lower<Value> {
        let name = self.super_name(prop)?;
        let (base, is_static) = self.super_class(prop.span)?;
        if is_static {
            let value = self.call_static(base, &name, arguments)?;
            return value.map_or_else(|| self.fail(prop.span, "a call of this value"), Ok);
        }
        let member = (name.as_str(), FunctionKind::Method);
        let (Some(owner), Some(this)) = (self.cx.owner(base, member, false), self.this_object()) else {
            return self.fail(prop.span, "a call of this value");
        };
        let method = self.cx.member(owner, member, false, prop.span)?;
        let this = self.cast(this, &method.signature.params[0]);
        let args = self.args(arguments, method.rest, &method.signature.params[1..])?;
        let args = [this].into_iter().chain(args).collect();
        Ok(self.call_op(Op::Call { function: method.name, args }, method.signature.ret))
    }

    /// `super.name`, which only reads a getter or a static field.
    pub fn super_member(&mut self, prop: &SuperPropExpr) -> Lower<Value> {
        let name = self.super_name(prop)?;
        let (base, is_static) = self.super_class(prop.span)?;
        if is_static {
            return self.read_static(base, &name, prop.span);
        }
        let member = (name.as_str(), FunctionKind::Getter);
        let (Some(owner), Some(this)) = (self.cx.owner(base, member, false), self.this_object()) else {
            return self.fail(prop.span, "a method as a value");
        };
        let getter = self.cx.member(owner, member, false, prop.span)?;
        let this = self.cast(this, &getter.signature.params[0]);
        Ok(self.call_op(Op::Call { function: getter.name, args: vec![this] }, getter.signature.ret))
    }
}
