//! The values of a union (052 FR-002), as 010 holds them: a pointer whose object tells the member, an optional value with
//! its tag, or a tag with the words of a payload.

use rtc_analysis::repr::Repr;
use rtc_codegen_common::layout::{BuiltInLayout, Part, Scalar, is_unit, optional_tag};
use rtc_codegen_common::objects::{self, ANY_PROMISE, NULL, STRING, SYMBOL, UNDEFINED, word_of};
use rtc_ir::{Type, Value};

use crate::func::{Codegen, FunctionCx, Parts};
use crate::module::Memory;
use crate::text::{Ty, Val};

/// The tag of an optional value that is a `member`.
fn tag_of(member: &Type) -> i64 {
    i64::from(optional_tag(member))
}

fn index(at: i64) -> Val {
    Val::int(Ty::I32, at)
}

impl<'m> FunctionCx<'_, 'm> {
    fn members(&self, union: u32) -> &'m [Type] {
        &self.cx.ir.unions[union as usize]
    }

    /// The members of the union of `value` and how it is held.
    fn union_of(&self, value: Value) -> Codegen<(&'m [Type], Repr)> {
        let ty = self.ty(value)?;
        let (Type::Union(union), Some(repr)) = (&ty, self.layout(&ty).repr) else {
            return Err(self.error("a member of what is not a union"));
        };
        Ok((self.members(*union), repr))
    }

    /// The place of the way a member is held among those of a general union.
    fn position(&self, reprs: &[Repr], member: &Type) -> Codegen<i64> {
        let found = objects::position(self.cx.ir, reprs, member);
        found.ok_or_else(|| self.error(format!("the union does not hold {member}")))
    }

    pub fn make_union(&mut self, union: u32, member: u32, value: Value) -> Codegen<Parts> {
        let layout = self.layout(&Type::Union(union));
        let member = &self.members(union)[member as usize];
        let parts = self.parts(value);
        let zeros = |parts: &[Part]| -> Parts { parts.iter().map(|part| Val::zero(Ty::of(part.scalar))).collect() };
        match &layout.repr {
            Some(Repr::Optional(_)) => {
                let value = if is_unit(member) { zeros(&layout.parts[1..]) } else { parts };
                Ok([Val::int(Ty::I8, tag_of(member))].into_iter().chain(value).collect())
            }
            Some(Repr::Union(reprs)) => {
                let mut out = vec![Val::int(Ty::I8, self.position(reprs, member)?)];
                out.extend(zeros(&layout.parts[1..]));
                let held = self.layout(member);
                for (part, value) in held.parts.iter().zip(parts) {
                    out[word_of(*part)] = self.word_from(value);
                }
                Ok(out)
            }
            _ => Ok(parts),
        }
    }

    pub fn union_payload(&mut self, value: Value, member: u32) -> Codegen<Parts> {
        let (members, repr) = self.union_of(value)?;
        let member = &members[member as usize];
        if is_unit(member) {
            return Ok(vec![Val::int(Ty::I64, if *member == Type::Null { NULL } else { UNDEFINED })]);
        }
        let parts = self.parts(value);
        Ok(match repr {
            Repr::Optional(_) => parts[1..].to_vec(),
            Repr::Union(_) => {
                let held = self.layout(member);
                held.parts.iter().map(|part| self.scalar_from(&parts[word_of(*part)], part.scalar)).collect()
            }
            _ => parts,
        })
    }

    /// The index of the member that a union holds.
    pub fn union_tag(&mut self, value: Value) -> Codegen<Val> {
        let (members, repr) = self.union_of(value)?;
        let parts = self.parts(value);
        let all: Vec<(i64, &Type)> = (0..).zip(members).collect();
        match &repr {
            Repr::Optional(_) => {
                let value = all.iter().find(|(_, m)| !is_unit(m)).map_or(0, |(at, _)| *at);
                let units = [Type::Null, Type::Undefined];
                let choose = |held, unit: &Type| self.choose_unit(&all, unit, (&parts[0], tag_of(unit)), held);
                Ok(units.iter().fold(index(value), choose))
            }
            Repr::Union(reprs) => self.general_tag(&all, reprs, &parts),
            Repr::Pointer => self.pointer_tag(&all, &parts[0]),
            _ => Ok(index(0)),
        }
    }

    /// The index of `unit` when `held` is the value that stands for it, and else `otherwise`.
    fn choose_unit(
        &mut self,
        members: &[(i64, &Type)],
        unit: &Type,
        (held, stands): (&Val, i64),
        otherwise: Val,
    ) -> Val {
        let Some((at, _)) = members.iter().find(|(_, member)| *member == unit) else { return otherwise };
        let is_unit = self.compare_with("eq", held, stands);
        self.select(&is_unit, &index(*at), &otherwise)
    }

    fn general_tag(&mut self, all: &[(i64, &Type)], reprs: &[Repr], parts: &[Val]) -> Codegen<Val> {
        let mut found = index(0);
        let mut pointers = Vec::new();
        let mut pointer_tag = 0;
        for (at, member) in all {
            let tag = self.position(reprs, member)?;
            if reprs[usize::try_from(tag).unwrap_or_default()] == Repr::Pointer {
                pointers.push((*at, *member));
                pointer_tag = tag;
                continue;
            }
            let holds = self.compare_with("eq", &parts[0], tag);
            found = self.select(&holds, &index(*at), &found);
        }
        if pointers.is_empty() {
            return Ok(found);
        }
        let (pointer, other, done) = (self.block(), self.block(), self.block());
        let result = self.param(done, Ty::I32);
        let is_pointer = self.compare_with("eq", &parts[0], pointer_tag);
        self.branch(&is_pointer, pointer, other, false);
        self.go_on_in(other);
        self.go(done, vec![found]);
        self.go_on_in(pointer);
        let found = self.pointer_tag(&pointers, &parts[1])?;
        self.go(done, vec![found]);
        self.go_on_in(done);
        Ok(result)
    }

    /// The index of the member that `word` is among members held as pointers.
    fn pointer_tag(&mut self, members: &[(i64, &Type)], word: &Val) -> Codegen<Val> {
        let (units, mut objects): (Vec<_>, Vec<_>) = members.iter().copied().partition(|(_, member)| is_unit(member));
        // `ptr`, or else an `Iterable`, is any object the others are not, and a class is told from its superclass.
        objects.sort_by_key(|(_, member)| objects::depth(self.cx.ir, member));
        if units.is_empty() {
            return self.object_tag(&objects, word);
        }
        let (object, unit, done) = (self.block(), self.block(), self.block());
        let result = self.param(done, Ty::I32);
        let found = self.choose_unit(&units, &Type::Undefined, (word, UNDEFINED), index(units[0].0));
        let is_object = self.compare_with("ugt", word, UNDEFINED);
        self.branch(&is_object, object, unit, false);
        self.go_on_in(unit);
        self.go(done, vec![found]);
        self.go_on_in(object);
        let found = self.object_tag(&objects, word)?;
        self.go(done, vec![found]);
        self.go_on_in(done);
        Ok(result)
    }

    /// The index of the member an object is of, by its header when there are several.
    fn object_tag(&mut self, objects: &[(i64, &Type)], object: &Val) -> Codegen<Val> {
        let Some(((first, _), rest)) = objects.split_first() else { return Ok(index(0)) };
        let mut found = index(*first);
        if rest.is_empty() {
            return Ok(found);
        }
        let id = self.load(Ty::I32, (object, 0), Memory::Header);
        let promises = objects.iter().filter(|(_, member)| matches!(member, Type::Promise(_))).count();
        for (at, member) in rest {
            let is_member = match member {
                Type::Str => self.compare_with("eq", &id, STRING),
                Type::Symbol => self.compare_with("eq", &id, SYMBOL),
                Type::Array(element) => {
                    let array = self.array_type(element);
                    self.compare("eq", &id, &array)
                }
                Type::Struct(shape) => {
                    let key = self.cx.shapes[*shape as usize].key.clone();
                    self.is_instance(&id, &key)
                }
                // It may have been made as one of a narrower value, so its own type does not tell it.
                Type::Promise(_) if promises == 1 => self.is_instance(&id, ANY_PROMISE),
                Type::Promise(value) => {
                    let key = BuiltInLayout::promise(self.cx.ir, value).key;
                    self.is_instance(&id, &key)
                }
                other => return Err(self.error(format!("no header tells a {other} from the other members"))),
            };
            found = self.select(&is_member, &index(*at), &found);
        }
        Ok(found)
    }

    /// A scalar as a word of a payload: its bits, and zeros above them.
    fn word_from(&mut self, value: Val) -> Val {
        let bits = if value.ty.is_float() { self.cast("bitcast", &value, value.ty.as_int()) } else { value };
        if bits.ty == Ty::I64 { bits } else { self.cast("zext", &bits, Ty::I64) }
    }

    /// The scalar in a word of a payload.
    fn scalar_from(&mut self, word: &Val, scalar: Scalar) -> Val {
        let ty = Ty::of(scalar);
        let int = ty.as_int();
        let bits = if int == Ty::I64 { word.clone() } else { self.cast("trunc", word, int) };
        if ty.is_float() { self.cast("bitcast", &bits, ty) } else { bits }
    }
}
