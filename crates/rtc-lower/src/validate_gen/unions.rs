//! The check of a union: which of its members a value is, and the issues of the one that it was meant to be.

use rtc_analysis::escape::Region as Decision;
use rtc_analysis::validated::{Asked, Classes, Kind, reached_with};
use rtc_ir::inst::IntCond;
use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::operators::type_name;

use super::{GIVEN_BACK, Issue, MOST_TRIED, Walk, Work, expected_of};

impl FunctionCx<'_, '_> {
    /// Checks `value` against a union: it is right when it is one of the members.
    pub(super) fn check_union(
        &mut self,
        value: Value,
        members: &[TypeId],
        to: (Walk, Option<BlockId>),
        span: Span,
    ) -> Lower<()> {
        let (walk, done) = to;
        let right = self.body.block();
        let asked = members.iter().map(|ty| self.cx.asked(*ty, span)).collect::<Lower<Vec<_>>>()?;
        let holds_itself = self.cx.holds_itself(members, &asked, span)?;
        let tried = if holds_itself && self.cx.is_guessed(&asked, span)? { self.trying(walk) } else { walk };
        let told = if holds_itself { self.cx.discriminant(&objects_of(&asked), span)? } else { None };
        let mut literals = told.iter().flat_map(|(name, literals)| literals.iter().map(move |literal| (name, literal)));
        for one in &asked {
            let next = self.body.block();
            if matches!(one.kind, Kind::Object(_))
                && let Some((name, literal)) = literals.next()
            {
                self.go_on_with(value, (name, literal), next, span)?;
            }
            let is_one = self.is_valid(value, one.ty, tried, span)?;
            self.body.branch(is_one, right, next);
            self.body.go_to(next);
        }
        if let Some(done) = done {
            self.closest_member(value, &asked, (walk, done), span)?;
            let is_unit = |kind: &Kind| kind.is_literal() || matches!(kind, Kind::Null | Kind::Undefined);
            let code = if asked.iter().all(|one| is_unit(&one.kind)) { "enum" } else { "type" };
            let expected = expected_of(&asked);
            if let Some(notes) = walk.notes {
                let message = self.string("");
                self.note(notes, Issue { code, expected: &expected, value }, message)?;
            }
            self.body.jump(done);
        } else {
            let no = self.boolean(false);
            self.body.end(Op::Return(Some(no)));
        }
        self.body.go_to(right);
        Ok(())
    }

    /// `walk` for the validation of a `ty`: with a limit when it has a union whose members are tried at each level.
    pub fn with_limit(&mut self, walk: Walk, ty: TypeId, span: Span) -> Lower<Walk> {
        let is_needed = self.cx.has_guesses(ty, span)?;
        Ok(if is_needed { Walk { work: Some(Work { left: self.limit(), is_tried: false }), ..walk } } else { walk })
    }

    /// A limit that nothing has taken from.
    fn limit(&mut self) -> Value {
        let (one, most) = (self.int(Type::I64, 1), self.int(Type::I64, MOST_TRIED));
        let left = self.new_array(&Type::I64, one, Decision::Heap);
        self.push(left, most);
        left
    }

    /// `walk` for the members of a union that are tried at each level. The first of such unions gives back a part of
    /// the limit, which never passes what one alone may take.
    fn trying(&mut self, walk: Walk) -> Walk {
        let left = match walk.work {
            Some(Work { is_tried: true, .. }) => return walk,
            Some(Work { left, .. }) => {
                let (zero, most) = (self.int(Type::I64, 0), self.int(Type::I64, MOST_TRIED));
                let now = self.element(left, zero, &Type::I64);
                let is_some = self.compare(IntCond::Sgt, now, zero);
                let now = self.either(is_some, &Type::I64, |_| now, |_| zero);
                let given = self.int(Type::I64, GIVEN_BACK);
                let more = self.sum(now, given);
                let is_most = self.compare(IntCond::Sgt, more, most);
                let more = self.either(is_most, &Type::I64, |_| most, |_| more);
                self.store_element(left, zero, more);
                left
            }
            None => self.limit(),
        };
        Walk { work: Some(Work { left, is_tried: true }), ..walk }
    }

    /// Goes on when `value` is an object whose property `name` is `literal`, and to `next` when it is not.
    pub fn go_on_with(&mut self, value: Value, (name, literal): (&str, &Kind), next: BlockId, span: Span) -> Lower<()> {
        let (inside, plain, found) = (self.body.block(), self.body.block(), self.body.block());
        let is_object = self.holds(value, |member| *member == Type::Ptr);
        self.body.branch(is_object, inside, next);
        self.body.go_to(inside);
        let object = self.payload(value, &Type::Ptr);
        let is_list = self.is_list_object(object);
        self.body.branch(is_list, next, plain);
        self.body.go_to(plain);
        let key = self.string(name);
        let held = self.property_of(object, key, span)?;
        let literal = self.only_value(literal);
        let is_it = self.strict_equal(held, literal, span)?;
        self.body.branch(is_it, found, next);
        self.body.go_to(found);
        Ok(())
    }

    /// Notes the issues of the member of a union that `value` was meant to be, and goes to `done`: the only one of its
    /// kind, or the one with its discriminant.
    fn closest_member(
        &mut self,
        value: Value,
        members: &[Asked],
        (walk, done): (Walk, BlockId),
        span: Span,
    ) -> Lower<()> {
        for held in [Type::F64, Type::Str] {
            let is_of = |kind: &Kind| match kind {
                Kind::Number | Kind::Native(_) => held == Type::F64,
                Kind::Text => held == Type::Str,
                _ => false,
            };
            let mut found = members.iter().filter(|one| is_of(&one.kind));
            let (Some(only), None) = (found.next(), found.next()) else { continue };
            let is_held = self.holds(value, |member| type_name(member) == type_name(&held));
            self.when_meant(is_held, value, only.ty, (walk, done), span)?;
        }
        let nested: Vec<&Asked> = members.iter().filter(|one| one.kind.is_nested()).collect();
        if nested.is_empty() {
            return Ok(());
        }
        let (inside, other) = (self.body.block(), self.body.block());
        let is_object = self.holds(value, |member| *member == Type::Ptr);
        self.body.branch(is_object, inside, other);
        self.body.go_to(inside);
        let object = self.payload(value, &Type::Ptr);
        let is_list = self.is_list_object(object);
        let (lists, objects): (Vec<&Asked>, Vec<&Asked>) =
            nested.into_iter().partition(|one| !matches!(one.kind, Kind::Object(_)));
        if let [only] = lists.as_slice() {
            self.when_meant(is_list, value, only.ty, (walk, done), span)?;
        }
        let is_plain = self.not(is_list);
        if let [only] = objects.as_slice() {
            self.when_meant(is_plain, value, only.ty, (walk, done), span)?;
        } else if let Some((name, known)) = self.cx.discriminant(&objects, span)? {
            let plain = self.body.block();
            self.body.branch(is_plain, plain, other);
            self.body.go_to(plain);
            let key = self.string(&name);
            let held = self.property_of(object, key, span)?;
            for (one, literal) in objects.iter().zip(&known) {
                let literal = self.only_value(literal);
                let is_it = self.strict_equal(held, literal, span)?;
                self.when_meant(is_it, value, one.ty, (walk, done), span)?;
            }
        }
        self.body.jump(other);
        self.body.go_to(other);
        Ok(())
    }

    /// Notes the issues of `value` as a `ty` where `is_meant` holds, and goes to `done`.
    fn when_meant(
        &mut self,
        is_meant: Value,
        value: Value,
        ty: TypeId,
        (walk, done): (Walk, BlockId),
        span: Span,
    ) -> Lower<()> {
        let (yes, next) = (self.body.block(), self.body.block());
        self.body.branch(is_meant, yes, next);
        self.body.go_to(yes);
        self.note_issues(value, ty, walk, span)?;
        self.body.jump(done);
        self.body.go_to(next);
        Ok(())
    }
}

/// The object types of the members of a union.
pub fn objects_of(members: &[Asked]) -> Vec<&Asked> {
    members.iter().filter(|one| matches!(one.kind, Kind::Object(_))).collect()
}

impl ModuleCx<'_> {
    /// Whether only its parts tell which of `members`, those of a union, a value is.
    fn is_guessed(&self, members: &[Asked], span: Span) -> Lower<bool> {
        let objects = objects_of(members);
        let lists = members.iter().filter(|one| one.kind.is_nested()).count() - objects.len();
        Ok(lists >= 2 || (objects.len() >= 2 && self.discriminant(&objects, span)?.is_none()))
    }

    /// Whether a `ty` has a union whose members are tried at each level of the value.
    fn has_guesses(&self, ty: TypeId, span: Span) -> Lower<bool> {
        let found = {
            let types = &mut *self.shared.types.borrow_mut();
            let found = reached_with(self.program(), types, ty, Classes::Taken);
            found.or_else(|wrong| self.fail(span, format!("a type with `{}`", types.display(wrong))))?
        };
        for one in &found {
            let Kind::Union(members) = &one.kind else { continue };
            let asked = members.iter().map(|ty| self.asked(*ty, span)).collect::<Lower<Vec<_>>>()?;
            if self.holds_itself(members, &asked, span)? && self.is_guessed(&asked, span)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether a value of a union has to be tried as several of its `members`, with parts that are values of the union.
    fn holds_itself(&self, members: &[TypeId], asked: &[Asked], span: Span) -> Lower<bool> {
        let objects = asked.iter().filter(|one| matches!(one.kind, Kind::Object(_))).count();
        let lists = asked.iter().filter(|one| one.kind.is_nested()).count() - objects;
        if objects < 2 && lists < 2 {
            return Ok(false);
        }
        let types = &mut *self.shared.types.borrow_mut();
        let is_same = |one: &Asked| matches!(&one.kind, Kind::Union(inside) if inside == members);
        for member in members {
            let found = reached_with(self.program(), types, *member, Classes::Taken);
            let found = found.or_else(|wrong| self.fail(span, format!("a union with `{}`", types.display(wrong))))?;
            if found.iter().any(is_same) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The property that tells the object types `objects` apart, with its literal in each one.
    pub fn discriminant(&self, objects: &[&Asked], span: Span) -> Lower<Option<(String, Vec<Kind>)>> {
        let Some(Asked { kind: Kind::Object(first), .. }) = objects.first() else { return Ok(None) };
        for candidate in first {
            let mut known: Vec<Kind> = Vec::new();
            for one in objects {
                let Kind::Object(properties) = &one.kind else { continue };
                let found = properties.iter().find(|p| p.name == candidate.name && !p.optional);
                let Some(found) = found else { break };
                let kind = self.asked(found.ty, span)?.kind;
                if !kind.is_literal() || known.contains(&kind) {
                    break;
                }
                known.push(kind);
            }
            if known.len() == objects.len() {
                return Ok(Some((candidate.name.clone(), known)));
            }
        }
        Ok(None)
    }
}
