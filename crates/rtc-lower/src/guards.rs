//! The calls of a type guard, `value is T` or `asserts value is T`. TypeScript believes the guard, and
//! compiled code reads the value as a `T` from then on, so the call makes it true: a value that is a `T` stays, one
//! that only has its form, as an object of `JSON.parse`, becomes one, and any other throws `ERR_BAD_CAST` (JD-058).

use rtc_analysis::validated::{guarded, is_made_from, reached};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{Expr, ExprOrSpread, MemberProp};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{TypeId, well_known};

use crate::assign::written_name;
use crate::calls::Arguments;
use crate::captures::declared;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::exprs::bare;
use crate::integers::native_of;
use crate::validate_gen::Walk;

/// Whether `expr` is a name or a property of one, which is what keeps the type that a guard tells.
fn is_place(expr: &Expr) -> bool {
    match bare(expr) {
        Expr::Ident(_) => true,
        Expr::Member(member) => {
            let is_known = match &member.prop {
                MemberProp::Computed(key) => matches!(bare(&key.expr), Expr::Lit(_)),
                _ => true,
            };
            is_known && (matches!(bare(&member.obj), Expr::This(_)) || is_place(&member.obj))
        }
        _ => false,
    }
}

impl ModuleCx<'_> {
    /// The argument that the call at `span` of `callee` tells the type of, and that type.
    fn guarded(&self, callee: &Expr, span: Span) -> Option<(usize, TypeId)> {
        let types = &mut self.shared.types.borrow_mut();
        guarded(self.shared.model, types, (self.file, callee, span), &self.env)
    }

    /// Whether a value can be made a `ty`, and then whether every one has to: a text of it loses its white space.
    fn is_made(&self, ty: TypeId) -> Option<bool> {
        let types = &mut self.shared.types.borrow_mut();
        let inside = reached(self.program(), types, ty).ok()?;
        Some(inside.iter().any(|one| one.refinements.trim))
    }

    /// Whether an object that an `unknown` holds is seen as a `target` only when it is one of its arrays or tuples.
    pub fn narrows_to_list(&self, target: &Type) -> bool {
        let members = self.members(target);
        !self.takes_unknown_list(target)
            && !members.contains(&Type::Ptr)
            && members.iter().any(|member| self.is_list(member))
    }
}

impl FunctionCx<'_, '_> {
    /// Makes the argument of a type guard a value of the type that the guard says, where the call gave `result`.
    pub fn keep_told(&mut self, callee: &Expr, arguments: &Arguments<'_>, result: Value) -> Lower<()> {
        let Some((at, told)) = self.cx.guarded(callee, arguments.span) else { return Ok(()) };
        let Some(ExprOrSpread { spread: None, expr }) = arguments.args.get(at) else { return Ok(()) };
        let place = bare(expr);
        if !is_place(place) || self.body.is_dead() {
            return Ok(());
        }
        let from = self.checked(place)?;
        if let Some(symbol) = self.cx.named(place) {
            self.own_copy(symbol);
        }
        let (yes, next) = (self.body.block(), self.body.block());
        if self.ty(result) == Type::I1 {
            self.body.branch(result, yes, next);
        } else {
            self.body.jump(yes);
        }
        self.body.go_to(yes);
        self.make_told(place, (from, told), next)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// `object`, which an `unknown` holds, as the array or the tuple of `target` that it was made as. A type guard made
    /// it one; what another comparison narrows and is none throws `ERR_BAD_CAST`.
    pub fn known_list(&mut self, object: Value, target: &Type, span: Span) -> Lower<Value> {
        let (join, out) = self.join(target.clone());
        for member in self.cx.members(target) {
            let op = match &member {
                Type::Array(element) => Op::ArrayOf { object, element: self.cx.identity(element) },
                Type::Struct(shape) if self.cx.is_tuple(&member) => Op::InstanceOf { value: object, shape: *shape },
                _ => continue,
            };
            let is_one = self.body.emit(op, Type::I1);
            let (yes, next) = (self.body.block(), self.body.block());
            self.body.branch(is_one, yes, next);
            self.body.go_to(yes);
            let list = self.cast(object, &member);
            let list = self.convert(list, target, span)?;
            self.body.jump_with(join, list);
            self.body.go_to(next);
        }
        self.is_no("array");
        self.body.go_to(join);
        Ok(out)
    }

    /// Stores in `place`, of type `from`, the `told` that its value is. The code goes to `next` when it is one already.
    fn make_told(&mut self, place: &Expr, (from, told): (TypeId, TypeId), next: rtc_ir::BlockId) -> Lower<()> {
        let span = place.span();
        let reference = self.reference(place)?;
        let value = self.load(&reference, span)?;
        let is_made = self.cx.is_made(told);
        let has_it = if is_made == Some(true) { self.boolean(false) } else { self.is_a(value, (from, told), span)? };
        let other = self.body.block();
        self.body.branch(has_it, next, other);
        self.body.go_to(other);
        let held = self.ty(value);
        let target = self.cx.value_type(told, span)?;
        if !self.cx.fits(&target, &held) || is_made.is_none() {
            self.fail_cast(told, &Type::Undefined);
            return Ok(());
        }
        let made = self.made_or_thrown(value, told, span)?;
        let made = self.convert(made, &held, span)?;
        self.store(&reference, made, span)
    }

    /// The `told` with the data of `value`; one without its form throws `ERR_BAD_CAST`.
    fn made_or_thrown(&mut self, value: Value, told: TypeId, span: Span) -> Lower<Value> {
        let unknown = self.cx.unknown();
        let value = self.convert(value, &unknown, span)?;
        let depth = self.int(Type::I64, 0);
        let walk = Walk { notes: None, depth, refine: None, work: None };
        let walk = self.with_limit(walk, told, span)?;
        let is_right = self.is_valid(value, told, walk, span)?;
        let (right, wrong) = (self.body.block(), self.body.block());
        self.body.branch(is_right, right, wrong);
        self.body.go_to(wrong);
        self.fail_cast(told, &Type::Undefined);
        self.body.go_to(right);
        self.made_of(value, told, None, span)
    }

    /// The call `told(value)` at `span`, with which the library gives a value that a type guard accepted, or the call
    /// of `filter` at `span` that runs as part of a chain: both have the type of the value and the one of the guard.
    pub fn accepted_by_guard(&mut self, value: Value, span: Span) -> Lower<Value> {
        let [from, told] = self.cx.given(span)[..] else { return self.fail(span, "a guarded value of no type") };
        let target = self.cx.value_type(told, span)?;
        if !is_made_from(&self.cx.shared.types.borrow(), from, told) {
            self.only_told(value, &target, (from, told), span)?;
            return self.retyped(value, span);
        }
        let is_made = self.cx.is_made(told);
        let has_it = if is_made == Some(true) { self.boolean(false) } else { self.is_a(value, (from, told), span)? };
        let (same, other) = (self.body.block(), self.body.block());
        let (join, out) = self.join(target.clone());
        self.body.branch(has_it, same, other);
        self.body.go_to(same);
        let held = self.convert_narrowed(value, &target, span)?;
        self.body.jump_with(join, held);
        self.body.go_to(other);
        if is_made.is_some() {
            let made = self.made_or_thrown(value, told, span)?;
            let made = self.convert(made, &target, span)?;
            self.body.jump_with(join, made);
        } else {
            self.fail_cast(told, &target);
        }
        self.body.go_to(join);
        Ok(out)
    }

    /// Throws `ERR_BAD_CAST` when `value`, declared as a `from`, is none of the `told` that a type guard left it as.
    /// The checker believes a guard that returns `false` too, and one that refuses some values of its type is wrong
    /// then.
    pub fn only_told(&mut self, value: Value, target: &Type, (from, told): (TypeId, TypeId), span: Span) -> Lower<()> {
        if self.body.is_dead() {
            return Ok(());
        }
        // Objects of any type are held in one way, and only their shape tells them apart.
        let is_known = !self.cx.type_members(from).contains(&well_known::UNKNOWN);
        if is_known && self.cx.members(target).contains(&Type::Ptr) {
            return self.only_if_is(value, (from, told), span);
        }
        self.only_of_kind(value, target, (from, told), span)
    }

    /// The same where how `value` is held tells whether it is a `told`, which is held as a `target`.
    pub fn only_of_kind(
        &mut self,
        value: Value,
        target: &Type,
        (from, told): (TypeId, TypeId),
        span: Span,
    ) -> Lower<()> {
        let source = self.ty(value);
        let is_any = self.cx.takes_any_number(&source);
        if is_any && self.cx.members(target).iter().any(|member| native_of(member).is_some()) {
            // Only its value says whether a number is one of a native type.
            return self.only_if_is(value, (from, told), span);
        }
        let members = self.cx.members(&source);
        let fits = |member: &Type| {
            self.cx.fits(member, target)
                || self.cx.is_match_as_texts(member, target)
                || is_any && self.cx.number_for(member, target).is_some()
        };
        let others: Vec<&Type> = members.iter().filter(|member| !fits(member)).collect();
        if others.is_empty() || others.len() == members.len() {
            return Ok(());
        }
        let is_other = self.holds(value, |member| others.contains(&member));
        let (wrong, next) = (self.body.block(), self.body.block());
        self.body.branch(is_other, wrong, next);
        self.body.go_to(wrong);
        self.fail_cast(told, &Type::Undefined);
        self.body.go_to(next);
        Ok(())
    }

    /// `value`, the one of `place`, which the program asks a type guard about, once it is what the checker says.
    pub fn read_told(&mut self, place: &Expr, value: Value, target: &Type) -> Lower<()> {
        let told = self.checked(place)?;
        let from = self.declared_type(bare(place))?.unwrap_or(told);
        self.only_told(value, target, (from, told), place.span())
    }

    /// The type that the declaration of `place`, a name or a property, gives it.
    fn declared_type(&self, place: &Expr) -> Lower<Option<TypeId>> {
        if let Some(symbol) = self.cx.named(place) {
            let program = self.cx.program();
            return Ok(Some(self.cx.concrete(program.symbols[declared(program, symbol)].ty)));
        }
        let Expr::Member(member) = place else { return Ok(None) };
        let Some(name) = written_name(&member.prop) else { return Ok(None) };
        let properties = self.cx.properties(&[self.checked(&member.obj)?], &name);
        let mut types: Vec<TypeId> = properties.iter().map(|property| property.ty).collect();
        if properties.iter().any(|property| property.optional) {
            types.push(well_known::UNDEFINED);
        }
        Ok((!types.is_empty()).then(|| self.cx.shared.types.borrow_mut().union(&types)))
    }
}
