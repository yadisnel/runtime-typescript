//! Members of a value whose type is a union held in several ways, such as `number[] | string[]` (009 FR-010): the code
//! asks which one the value is, and each has its own place for the member.

use rtc_ir::inst::IntCond;
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::MemberExpr;
use rtc_swc::common::Span;
use rtc_types::intern::{TypeId, well_known};
use rtc_types::lists::has_member;

use crate::assign::Reference;
use crate::context::{FunctionCx, Lower};
use crate::matches::is_of_match;
use crate::operators::type_name;
use crate::shape_walk::array_index;
use crate::ssa::index;
use crate::symbols::DESCRIPTION;

/// The name of the length of a list.
const LENGTH: &str = "length";

/// What a member access asks for, once its key has run.
#[derive(Clone, Debug)]
pub(crate) enum Part {
    Named(String),
    /// The element at an index, a `number`.
    At(Value),
    /// The property that a string names.
    Any(Value),
}

/// The type of the checker for a primitive with members that is held as `ty`.
fn primitive(ty: &Type) -> Option<TypeId> {
    match ty {
        Type::Str => Some(well_known::STRING),
        Type::F64 => Some(well_known::NUMBER),
        Type::I1 => Some(well_known::BOOLEAN),
        Type::BigInt => Some(well_known::BIGINT),
        Type::Symbol => Some(well_known::SYMBOL),
        _ => None,
    }
}

impl FunctionCx<'_, '_> {
    /// The place `member` names in `value`, whose type is a union.
    pub fn member_of_union(&mut self, member: &MemberExpr, value: Value) -> Lower<Reference> {
        let of = self.checked(&member.obj)?;
        let receivers = self.cx.type_members(of);
        let place = |part| Reference::OfUnion { value, receivers: receivers.clone(), part };
        if self.cx.is_position(member) {
            let at = self.position(member, "this member of a union")?;
            return Ok(place(Part::At(at)));
        }
        if let Some(name) = self.name_of_any(member, &receivers)? {
            return Ok(place(Part::Any(name)));
        }
        self.keyed(member, |_, name| Ok(place(Part::Named(name))))
    }

    /// The place of `part` in `object`, an object of one of the types `receivers`.
    fn place_in_object(&mut self, object: Value, receivers: &[TypeId], part: &Part, span: Span) -> Lower<Reference> {
        let mut objects = Vec::new();
        for receiver in receivers {
            let ty = self.cx.value_type(*receiver, span)?;
            if self.cx.members(&ty).contains(&Type::Ptr) {
                objects.push(*receiver);
            }
        }
        match part {
            Part::Named(name) => Ok(Reference::Property { object, receivers: objects, name: name.clone() }),
            Part::Any(name) => Ok(Reference::Named { object, receivers: objects, name: *name }),
            Part::At(at) if self.has_number_index(&objects) => {
                Ok(Reference::Indexed { object, receivers: objects, at: *at })
            }
            Part::At(_) => self.fail(span, "a member whose name is not known"),
        }
    }

    /// The place of `part` in `object`, one of the ways to hold a value of the types `receivers`.
    fn place_in(&mut self, object: Value, receivers: &[TypeId], part: &Part, span: Span) -> Lower<Reference> {
        let ty = self.ty(object);
        if ty == Type::Ptr {
            return self.place_in_object(object, receivers, part, span);
        }
        if let (Type::Closure(_), Part::Named(name)) = (&ty, part) {
            let receivers = receivers.iter().flat_map(|receiver| self.cx.functions_among(*receiver)).collect();
            return Ok(Reference::OfFunction { function: object, receivers, name: name.clone() });
        }
        let size = self.cx.tuple_size(&ty);
        let at = match (part, &ty, size) {
            (Part::Named(name), Type::Array(_), _) if name == LENGTH => return Ok(Reference::Length(object)),
            (Part::Named(name), Type::Array(element), _) if is_of_match(name) => {
                return Ok(Reference::OfMatch { list: object, element: (**element).clone(), name: name.clone() });
            }
            (Part::Named(name), Type::Str, _) if name == LENGTH => return Ok(Reference::TextLength(object)),
            (Part::Named(name), Type::Symbol, _) if name == DESCRIPTION => return Ok(self.description(object)),
            (Part::Named(name), _, Some(size)) if name == LENGTH => return Ok(Reference::Size(size)),
            (Part::Named(name), _, Some(size)) => {
                let Some(position) = (0..size).find(|at| at.to_string() == *name) else {
                    return self.fail(span, "this member of a tuple");
                };
                let ty = self.cx.field_of(&ty, position);
                return Ok(Reference::Position { tuple: object, field: index(position), ty });
            }
            (Part::Named(name), ..) => match name.parse() {
                Ok(number) => self.number(number),
                Err(_) => return self.fail(span, format!("the member `{name}` of a value of type {ty}")),
            },
            (Part::At(at), ..) => *at,
            (Part::Any(_), ..) => return self.fail(span, "a member whose name is not known"),
        };
        match (ty, size) {
            (Type::Array(element), _) => Ok(Reference::Element { array: object, at, element: *element }),
            (Type::Str, _) => Ok(Reference::Unit { text: object, at }),
            (_, Some(_)) => Ok(Reference::PositionAt { tuple: object, at }),
            (ty, None) => self.fail(span, format!("a member of a value of type {ty}")),
        }
    }

    /// The value of `part` in `value`, as a value of any of the types it has there.
    pub fn load_of_union(&mut self, value: Value, receivers: &[TypeId], part: &Part, span: Span) -> Lower<Value> {
        self.each_way(value, span, |f, object| f.load_in(object, receivers, part, span))
    }

    /// The value of the member `name` of `value`, of one of the types `receivers`, however it is held.
    pub fn read_member(&mut self, value: Value, receivers: &[TypeId], name: &str, span: Span) -> Lower<Value> {
        match self.ty(value) {
            Type::Ptr => self.read_property(value, receivers, name, span),
            Type::Union(_) => self.load_of_union(value, receivers, &Part::Named(name.to_owned()), span),
            _ => self.load_in(value, receivers, &Part::Named(name.to_owned()), span),
        }
    }

    /// The value of `part` in `object`, one of the ways to hold a value of the types `receivers`. A primitive lacks the
    /// members that an interface says are optional; a text has its units, whose names are their numbers. The value is not
    /// the primitive when none of `receivers` takes it: the variable had a wider type before a test of the program.
    fn load_in(&mut self, object: Value, receivers: &[TypeId], part: &Part, span: Span) -> Lower<Value> {
        let ty = self.ty(object);
        let is_unit = |name: &str| ty == Type::Str && array_index(name).is_some();
        if let (Part::Named(name), Some(primitive)) = (part, primitive(&ty))
            && !is_unit(name)
            && (!has_member(&mut self.cx.shared.types.borrow_mut(), primitive, name)
                || !self.takes(receivers, &ty, span)?)
        {
            return Ok(self.undefined());
        }
        let place = self.place_in(object, receivers, part, span)?;
        self.load(&place, span)
    }

    /// Whether a value held as `ty` may be one of the types `receivers`.
    fn takes(&mut self, receivers: &[TypeId], ty: &Type, span: Span) -> Lower<bool> {
        for receiver in receivers {
            let held = self.cx.value_type(*receiver, span)?;
            if self.cx.members(&held).contains(ty) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Writes `value` at the place of the member. A primitive has no place to write, and throws.
    pub fn store_of_union(
        &mut self,
        (object, receivers, part): (Value, &[TypeId], &Part),
        value: Value,
        span: Span,
    ) -> Lower<()> {
        self.each_way(object, span, |f, object| {
            if matches!(part, Part::Named(_)) && primitive(&f.ty(object)).is_some() {
                f.never_fits(&Type::Ptr);
                return Ok(f.undefined());
            }
            let place = f.place_in(object, receivers, part, span)?;
            f.store_if_fits(&place, value, span)
        })?;
        Ok(())
    }

    /// Writes `value` at `place`. TypeScript accepts a value that fits the element of any member of the union, and a list
    /// that has no room for it throws.
    fn store_if_fits(&mut self, place: &Reference, value: Value, span: Span) -> Lower<Value> {
        let (Reference::Element { element: kept, .. } | Reference::Position { ty: kept, .. }) = place else {
            self.store(place, value, span)?;
            return Ok(self.undefined());
        };
        let from = self.ty(value);
        if !matches!(from, Type::Union(_)) && self.cx.fits(&from, kept) {
            self.store(place, value, span)?;
            return Ok(self.undefined());
        }
        if !matches!(from, Type::Union(_)) {
            self.never_fits(kept);
            return Ok(self.undefined());
        }
        self.per_member(value, &Type::Undefined, |f, inner, member| {
            if f.cx.fits(member, kept) {
                f.store(place, inner, span)?;
            } else {
                f.never_fits(kept);
            }
            Ok(Some(f.undefined()))
        })
    }

    /// Throws: the list keeps values of the type `kept` alone.
    pub fn never_fits(&mut self, kept: &Type) {
        let shown = self.cx.members(kept).iter().map(type_name).collect::<Vec<_>>().join(" | ");
        let shown = self.string(&shown);
        self.call_runtime("rt_cast_fail", vec![shown]);
        self.body.end(Op::Unreachable);
    }

    /// What `each` gives for `value`, whose type is a union, as the member it holds.
    fn each_way(
        &mut self,
        value: Value,
        span: Span,
        mut each: impl FnMut(&mut Self, Value) -> Lower<Value>,
    ) -> Lower<Value> {
        let union = self.ty(value);
        let mut ways = Vec::new();
        for (position, member) in self.cx.members(&union).iter().enumerate() {
            let (chosen, next) = (self.body.block(), self.body.block());
            let tag = self.tag(value);
            let wanted = self.int(Type::I32, i64::from(index(position)));
            let is_member = self.compare(IntCond::Eq, tag, wanted);
            self.body.branch(is_member, chosen, next);
            self.body.go_to(chosen);
            let object = self.payload(value, member);
            let made = each(self, object)?;
            let done = self.body.block();
            self.body.jump(done);
            ways.push((done, made));
            self.body.go_to(next);
        }
        self.body.end(Op::Unreachable);
        self.join_ways(ways, span)
    }
}
