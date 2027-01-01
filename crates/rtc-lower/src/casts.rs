//! `value as T` and `<T>value`: nothing runs when every value of the type before fits in `T`; a cast to a subclass or
//! to some members of a union asks the value and throws `ERR_BAD_CAST` when it is of none of them.

use rtc_ir::inst::BinaryOp;
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Property, Type as Checked, TypeId};
use rtc_types::relate::Relations;

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::instances::ClassKey;
use crate::integers::is_number;
use crate::types::any_closure;
use crate::unknown_numbers::is_long;

/// Whether values of the types `one` and `other` are told apart by nothing but what they hold.
fn same_kind(one: &Type, other: &Type) -> bool {
    kind_name(one) == kind_name(other)
}

/// What `typeof` says of the values of `ty`, a member of a union, or the literal type they have.
pub(crate) fn kind_name(ty: &Type) -> &'static str {
    match ty {
        Type::I1 => "boolean",
        ty if is_number(ty) => "number",
        Type::Str => "string",
        Type::BigInt => "bigint",
        Type::Symbol => "symbol",
        Type::Closure(_) => "function",
        Type::Null => "null",
        Type::Undefined | Type::Void => "undefined",
        _ => "object",
    }
}

/// What `typeof` says of the values of each of `members`.
fn kinds_of(members: &[Type]) -> String {
    members.iter().map(kind_name).collect::<Vec<_>>().join(" | ")
}

/// Whether the values of `ty` are primitives other than `null` and `undefined`.
fn is_primitive(ty: &Type) -> bool {
    matches!(kind_name(ty), "boolean" | "number" | "string" | "bigint" | "symbol")
}

impl ModuleCx<'_> {
    /// The types a value of type `from` is asked for when it is cast to `to`; none when it needs no question.
    fn cast_parts(&self, from: TypeId, to: TypeId) -> Option<Vec<TypeId>> {
        let types = &mut *self.shared.types.borrow_mut();
        let mut relations = Relations::default();
        if relations.assignable(types, from, to) {
            return None;
        }
        let members = types.members(from);
        let (mut parts, others): (Vec<TypeId>, Vec<TypeId>) =
            members.into_iter().partition(|member| relations.assignable(types, *member, to));
        // What `to` names of a wider member: a subclass, `true` of `boolean`.
        for target in types.members(to) {
            if !parts.contains(&target) && others.iter().any(|other| relations.assignable(types, target, *other)) {
                parts.push(target);
            }
        }
        // Neither type takes the other, as those of `Readonly<Date>` and `Date` when a class of the core has other names
        // for the members with several signatures: the object says of what class it is.
        if parts.is_empty() {
            let is_object = |ty: &TypeId| match types.get(*ty) {
                Checked::Object { calls, .. } => calls.is_empty(),
                other => matches!(other, Checked::Instance { .. }),
            };
            parts.extend(types.members(to).into_iter().filter(is_object));
        }
        Some(parts)
    }

    /// The class whose objects have the type `ty`.
    fn class_named(&self, ty: TypeId) -> Option<ClassKey> {
        let class = self.program().class_of_instance(ty)?;
        let classes = &self.shared.instances.classes;
        (0..classes.len()).find(|key| classes[*key].class == class)
    }
}

impl FunctionCx<'_, '_> {
    /// `inner` as the type that the cast `expr` names.
    pub fn cast_expr(&mut self, expr: &Expr, inner: &Expr) -> Lower<Value> {
        let value = self.expr(inner)?;
        let (from, to) = (self.checked(inner)?, self.checked(expr)?);
        self.as_type(value, (from, to), expr.span())
    }

    /// Throws when `value`, of the checker's type `from`, is no `to`.
    pub fn only_if_is(&mut self, value: Value, (from, to): (TypeId, TypeId), span: Span) -> Lower<()> {
        let Some(parts) = self.cx.cast_parts(from, to) else { return Ok(()) };
        let is_one = self.is_one_of(value, &parts, span)?;
        let (wrong, next) = (self.body.block(), self.body.block());
        self.body.branch(is_one, next, wrong);
        self.body.go_to(wrong);
        self.fail_cast(to, &Type::Undefined);
        self.body.go_to(next);
        Ok(())
    }

    /// Whether `value`, of the checker's type `from`, is a `to`.
    pub fn is_a(&mut self, value: Value, (from, to): (TypeId, TypeId), span: Span) -> Lower<Value> {
        match self.cx.cast_parts(from, to) {
            Some(parts) => self.is_one_of(value, &parts, span),
            None => Ok(self.boolean(true)),
        }
    }

    /// Throws the `ERR_BAD_CAST` of a value that is no `ty`, where a `result` is asked for.
    pub fn fail_cast(&mut self, ty: TypeId, result: &Type) -> Value {
        let shown = self.cx.shared.types.borrow().display(ty);
        self.is_no(&shown);
        self.never(result.clone())
    }

    /// Throws the `ERR_BAD_CAST` of a value that is held in none of the ways of `ty`, if some path leads here.
    pub fn is_none_of(&mut self, ty: &Type) {
        if self.body.is_reached() {
            self.is_no(&kinds_of(&self.cx.members(ty)));
        } else {
            self.body.end(Op::Unreachable);
        }
    }

    pub fn is_no(&mut self, shown: &str) {
        let shown = self.string(shown);
        self.call_runtime("rt_cast_fail", vec![shown]);
        self.body.end(Op::Unreachable);
    }

    /// `value`, given for a parameter of type `ty`: it throws when it holds a value of a kind that `ty` does not have.
    /// A list is one when `takes_lists` says that no object type of the parameter admits it.
    pub fn taken(&mut self, value: Value, ty: &Type, takes_lists: bool) -> Value {
        let source = self.ty(value);
        let members = self.cx.members(&source);
        let targets = self.cx.members(ty);
        let wrong = self.wrong_kinds(&members, ty, takes_lists);
        if wrong.is_empty() || self.body.is_dead() {
            return value;
        }
        if wrong.len() == members.len() {
            self.is_no(&kinds_of(&targets));
            return self.never(ty.clone());
        }
        self.refuse(value, &wrong, ty);
        value
    }

    /// `value`, which goes where a `ty` is asked for: it throws when it holds a primitive and `ty` has only objects.
    pub fn without_primitives(&mut self, value: Value, ty: &Type) -> Value {
        let wrong = self.primitives_beside(&self.ty(value), ty);
        if !wrong.is_empty() {
            self.refuse(value, &wrong, ty);
        }
        value
    }

    /// The primitives of the union `source` that a `ty`, which has only objects, does not hold.
    pub fn primitives_beside(&self, source: &Type, ty: &Type) -> Vec<Type> {
        let targets = self.cx.members(ty);
        if !matches!(source, Type::Union(_)) || !targets.contains(&Type::Ptr) {
            return Vec::new();
        }
        let is_held = |member: &Type| {
            self.cx.fits(member, ty)
                || self.cx.is_match_as_texts(member, ty)
                || targets.iter().any(|to| same_kind(member, to))
        };
        let mut wrong = self.cx.members(source);
        wrong.retain(|member| is_primitive(member) && !is_held(member));
        wrong
    }

    /// Throws when `value`, given for a `ty`, holds one of the members `wrong` of its type.
    pub fn refuse(&mut self, value: Value, wrong: &[Type], ty: &Type) {
        let source = self.ty(value);
        let (refused, next) = (self.body.block(), self.body.block());
        let is_refused = self.holds(value, |member| wrong.contains(member));
        self.body.branch(is_refused, refused, next);
        self.body.go_to(refused);
        match self.groups.get(&value).copied() {
            Some(at) if self.cx.is_group_as_text(&source, ty) => self.is_no_group(at),
            _ => self.is_no(&kinds_of(&self.cx.members(ty))),
        }
        self.body.go_to(next);
    }

    /// The types among `members` of the values of a kind that `ty` does not have.
    fn wrong_kinds(&self, members: &[Type], ty: &Type, takes_lists: bool) -> Vec<Type> {
        let targets = self.cx.members(ty);
        let is_refused = |member: &Type| {
            !takes_lists
                && self.cx.is_list(member)
                && !self.cx.is_unknown(ty)
                && !targets.iter().any(|ty| self.cx.is_list(ty))
        };
        // Nothing in a function of type `unknown` says how it is called.
        let is_untold = |member: &Type| *member == any_closure();
        let is_wrong = |member: &Type| {
            let has_kind = targets.iter().any(|to| same_kind(member, to));
            // A promise that does not fit holds nothing that the one asked for may hold.
            let is_other = matches!(member, Type::Promise(_));
            // An object type takes a list, unless the checker says that this one does not.
            is_refused(member) || (!self.cx.fits(member, ty) && (is_untold(member) || is_other || !has_kind))
        };
        members.iter().filter(|member| is_wrong(member)).cloned().collect()
    }

    /// Whether `value` is of a kind that `ty` does not have; nothing when it never is.
    pub fn is_unfit(&mut self, value: Value, ty: &Type) -> Option<Value> {
        let wrong = self.wrong_kinds(&self.cx.members(&self.ty(value)), ty, true);
        (!wrong.is_empty()).then(|| self.holds(value, |member| wrong.contains(member)))
    }

    /// `value` to be written in the property `name` of a value of one of the types `receivers`. An optional property
    /// does not take `undefined` unless its type says so, but TypeScript lets a `T[K]` bring one: that throws.
    pub fn accepted(&mut self, value: Value, receivers: &[TypeId], name: &str, span: Span) -> Lower<Value> {
        let ty = self.ty(value);
        let mut members = self.cx.members(&ty);
        if !members.contains(&Type::Undefined) {
            return Ok(value);
        }
        let properties = self.cx.properties(receivers, name);
        for property in &properties {
            // `unknown` has `undefined` as `string | undefined` does.
            let held = self.cx.value_type(property.ty, span)?;
            if !property.optional || self.cx.members(&held).contains(&Type::Undefined) {
                return Ok(value);
            }
        }
        let Some(property) = properties.first() else { return Ok(value) };
        let (wrong, next) = (self.body.block(), self.body.block());
        let is_missing = self.holds(value, |member| *member == Type::Undefined);
        self.body.branch(is_missing, wrong, next);
        self.body.go_to(wrong);
        self.fail_cast(property.ty, &Type::Undefined);
        self.body.go_to(next);
        members.retain(|member| *member != Type::Undefined);
        if members.is_empty() {
            return Ok(value);
        }
        let ty = self.cx.union(&members);
        self.convert(value, &ty, span)
    }

    /// Whether `value` is of one of the types `parts`.
    fn is_one_of(&mut self, value: Value, parts: &[TypeId], span: Span) -> Lower<Value> {
        let mut wanted = Vec::new();
        for part in parts {
            wanted.push((*part, self.cx.value_type(*part, span)?));
        }
        if !matches!(self.ty(value), Type::Union(_)) {
            return self.is_one_of_kind((value, false), &wanted, span);
        }
        let is_any = self.cx.takes_any_number(&self.ty(value));
        let is_one = |f: &mut Self, inner, _: &Type| f.is_one_of_kind((inner, is_any), &wanted, span).map(Some);
        self.per_member(value, &Type::I1, is_one)
    }

    /// The same for a value that is held in one way, a member of an `unknown` when `is_any` says so.
    fn is_one_of_kind(
        &mut self,
        (value, is_any): (Value, bool),
        wanted: &[(TypeId, Type)],
        span: Span,
    ) -> Lower<Value> {
        let kind = self.ty(value);
        let (join, out) = self.join(Type::I1);
        for (part, ty) in wanted {
            let is_list = self.is_list_of(value, &kind, ty);
            if let Some(is_one) = is_list.or_else(|| self.is_native(value, ty).filter(|_| is_any)) {
                let (yes, next) = (self.body.block(), self.body.block());
                self.body.branch(is_one, yes, next);
                self.body.go_to(yes);
                let found = self.boolean(true);
                self.body.jump_with(join, found);
                self.body.go_to(next);
                continue;
            }
            // Nothing in a function or a promise says what it gives: whoever asks for it checks that.
            let is_told_later = matches!(kind, Type::Closure(_) | Type::Promise(_)) && self.cx.fits(&kind, ty);
            let is_view = self.cx.is_view(&kind) || self.cx.members(ty).iter().any(|member| self.cx.is_view(member));
            let is_held = self.cx.members(ty).contains(&kind) || is_any && is_long(&kind) && *ty == Type::F64;
            if !(is_held || is_told_later || is_view && self.cx.fits(&kind, ty)) {
                continue;
            }
            let (yes, next) = (self.body.block(), self.body.block());
            let is_of = self.is_of_type(value, *part, span)?;
            self.body.branch(is_of, yes, next);
            self.body.go_to(yes);
            let found = self.boolean(true);
            self.body.jump_with(join, found);
            self.body.go_to(next);
        }
        let none = self.boolean(false);
        self.body.jump_with(join, none);
        self.body.go_to(join);
        Ok(out)
    }

    /// Whether the array `value`, of type `kind`, was made as one of the arrays of `ty`; none when `ty` takes it as it is.
    fn is_list_of(&mut self, value: Value, kind: &Type, ty: &Type) -> Option<Value> {
        let members = self.cx.members(ty);
        let has_lists = members.iter().any(|ty| matches!(ty, Type::Array(_)));
        if !has_lists || !matches!(kind, Type::Array(_)) || members.contains(kind) || self.cx.fits(kind, ty) {
            return None;
        }
        let object = self.cast(value, &Type::Ptr);
        let mut out = None;
        for member in &members {
            let Type::Array(element) = member else { continue };
            let element = self.cx.identity(element);
            let is_one = self.body.emit(Op::ArrayOf { object, element }, Type::I1);
            out = Some(out.map_or(is_one, |before| self.binary(BinaryOp::Bor, before, is_one, Type::I1)));
        }
        out
    }

    /// Whether `value`, which is held as the values of `ty` are, is one of them.
    fn is_of_type(&mut self, value: Value, ty: TypeId, span: Span) -> Lower<Value> {
        if let Some(literal) = self.literal_value(ty) {
            return self.strict_equal(value, literal, span);
        }
        let kind = self.ty(value);
        if kind != Type::Ptr && !(self.cx.is_view(&kind) && self.cx.value_type(ty, span)? == Type::Ptr) {
            return Ok(self.boolean(true));
        }
        let value = self.seen_through(value);
        if self.ty(value) != Type::Ptr {
            return self.per_member(value, &Type::I1, |f, inner, member| {
                let is_of = if *member == Type::Ptr { f.is_of_type(inner, ty, span)? } else { f.boolean(false) };
                Ok(Some(is_of))
            });
        }
        if let Some(class) = self.cx.class_named(ty) {
            let Type::Struct(shape) = self.cx.class_type(class, span)? else { return Ok(self.boolean(false)) };
            return Ok(self.body.emit(Op::InstanceOf { value, shape }, Type::I1));
        }
        // No object is of a class that the program never makes.
        if self.cx.program().class_of_instance(ty).is_some() {
            return Ok(self.boolean(false));
        }
        self.has_shape_of(value, ty, span)
    }

    /// Whether the object `value` has a shape that the object type `ty` admits, and the literals its properties ask for.
    fn has_shape_of(&mut self, value: Value, ty: TypeId, span: Span) -> Lower<Value> {
        let shapes = self.cx.admitted(&[ty]);
        let properties = self.cx.shared.types.borrow_mut().declared_properties(ty);
        let (join, out) = self.join(Type::I1);
        for &shape in shapes.iter() {
            let Type::Struct(shape) = self.cx.own_shape_type(shape, span)? else { continue };
            let (yes, next) = (self.body.block(), self.body.block());
            let held = self.body.emit(Op::InstanceOf { value, shape }, Type::I1);
            self.body.branch(held, yes, next);
            self.body.go_to(yes);
            let same = self.has_literals(value, ty, &properties, span)?;
            self.body.jump_with(join, same);
            self.body.go_to(next);
        }
        let none = self.boolean(false);
        self.body.jump_with(join, none);
        self.body.go_to(join);
        Ok(out)
    }

    fn has_literals(&mut self, value: Value, ty: TypeId, properties: &[Property], span: Span) -> Lower<Value> {
        let (join, out) = self.join(Type::I1);
        for property in properties.iter().filter(|p| !p.optional) {
            let Some(literal) = self.literal_value(property.ty) else { continue };
            let (next, other) = (self.body.block(), self.body.block());
            let same = self.with_field(value, (&[ty], &property.name, span), &Type::I1, |f, held| {
                let Some(held) = held else { return Ok(Some(f.boolean(false))) };
                f.strict_equal(held, literal, span).map(Some)
            })?;
            self.body.branch(same, next, other);
            self.body.go_to(other);
            let no = self.boolean(false);
            self.body.jump_with(join, no);
            self.body.go_to(next);
        }
        let yes = self.boolean(true);
        self.body.jump_with(join, yes);
        self.body.go_to(join);
        Ok(out)
    }

    /// The only value of the literal type `ty`.
    fn literal_value(&mut self, ty: TypeId) -> Option<Value> {
        match self.cx.structure(ty) {
            Checked::StringLiteral(text) => Some(self.string(&text)),
            Checked::NumberLiteral(bits) => Some(self.number(f64::from_bits(bits))),
            Checked::BigIntLiteral(digits) => Some(self.body.emit(Op::Bigconst(digits), Type::BigInt)),
            Checked::BooleanLiteral(value) => Some(self.boolean(value)),
            Checked::EnumMember { value, .. } => self.literal_value(value),
            _ => None,
        }
    }
}
