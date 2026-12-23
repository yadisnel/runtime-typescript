//! The values of a union (012 FR-001), as 010 holds them: a pointer whose object tells the member, an optional value
//! with its tag, or a tag with the words of a payload.

use rtc_analysis::repr::Repr;
use rtc_codegen_common::layout::{self, BuiltInLayout, PAYLOAD_OFFSET, Part, Scalar, WORD, is_unit};
use rtc_cranelift::ir::condcodes::IntCC;
use rtc_cranelift::ir::{self, InstBuilder, MemFlagsData, types};
use rtc_ir::{Type, Value};

use crate::func::{Codegen, FunctionCx, Parts};
use crate::insts::UNDEFINED;
use crate::object::clif;

/// The tags of an optional value.
const VALUE: i64 = 0;
const IS_NULL: i64 = 1;
const IS_UNDEFINED: i64 = 2;

/// The scalars of an optional value that is `null` when `is_null`, a flag of 8 bits, is [`IS_NULL`].
pub fn null_when(is_null: ir::Value, value: ir::Value) -> Parts {
    vec![is_null, value]
}

/// The tag of an optional value that is a `member`.
fn tag_of(member: &Type) -> i64 {
    match member {
        Type::Null => IS_NULL,
        Type::Undefined => IS_UNDEFINED,
        _ => VALUE,
    }
}

/// The name, after `rt.type.`, of the entry with the ids of every promise.
pub(crate) const ANY_PROMISE: &str = "promise";

/// The type id of a string.
const STRING: i64 = 2;
/// The id of a symbol.
const SYMBOL: i64 = 12;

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
        let held = layout::repr(self.cx.ir, member);
        let found = (0..).zip(reprs).find(|(_, repr)| held.as_ref() == Some(repr)).map(|(at, _)| at);
        found.ok_or_else(|| self.error(format!("the union does not hold {member}")))
    }

    pub fn make_union(&mut self, union: u32, member: u32, value: Value) -> Codegen<Parts> {
        let layout = self.layout(&Type::Union(union));
        let member = &self.members(union)[member as usize];
        let parts = self.parts(value);
        match &layout.repr {
            Some(Repr::Optional(_)) => {
                let tag = self.int(types::I8, tag_of(member));
                let value = if is_unit(member) { self.zeros(&layout.parts[1..]) } else { parts };
                Ok([tag].into_iter().chain(value).collect())
            }
            Some(Repr::Union(reprs)) => {
                let tag = self.position(reprs, member)?;
                let tag = self.int(types::I8, tag);
                let mut out = vec![tag];
                out.extend(self.zeros(&layout.parts[1..]));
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
            return Ok(vec![self.int(types::I64, if *member == Type::Null { 0 } else { UNDEFINED })]);
        }
        let parts = self.parts(value);
        Ok(match repr {
            Repr::Optional(_) => parts[1..].to_vec(),
            Repr::Union(_) => {
                let held = self.layout(member);
                held.parts.iter().map(|part| self.scalar_from(parts[word_of(*part)], part.scalar)).collect()
            }
            _ => parts,
        })
    }

    /// The index of the member that a union holds.
    pub fn union_tag(&mut self, value: Value) -> Codegen<ir::Value> {
        let (members, repr) = self.union_of(value)?;
        let parts = self.parts(value);
        let all: Vec<(i64, &Type)> = (0..).zip(members).collect();
        match &repr {
            Repr::Optional(_) => {
                let value = all.iter().find(|(_, m)| !is_unit(m)).map_or(0, |(at, _)| *at);
                let mut index = self.int(types::I32, value);
                for (tag, unit) in [(IS_NULL, Type::Null), (IS_UNDEFINED, Type::Undefined)] {
                    index = self.choose_unit(&all, &unit, (parts[0], tag), index);
                }
                let tags = members.iter().map(tag_of).collect();
                self.optional_tags.insert(index, (parts[0], tags));
                Ok(index)
            }
            Repr::Union(reprs) => self.general_tag(&all, reprs, &parts),
            Repr::Pointer => self.pointer_tag(&all, parts[0]),
            _ => Ok(self.int(types::I32, 0)),
        }
    }

    /// Whether `index`, from [`Self::union_tag`], is `member`, a constant, when it is that of an optional value: a test
    /// of its tag, which is the answer itself when the value is `null` or not.
    pub fn optional_test(&mut self, index: ir::Value, member: ir::Value) -> Option<ir::Value> {
        let (held, tags) = self.optional_tags.get(&index)?;
        let inst = self.b.func.dfg.value_def(member).inst()?;
        let ir::InstructionData::UnaryImm { imm, .. } = self.b.func.dfg.insts[inst] else { return None };
        let tag = *tags.get(usize::try_from(imm.bits()).ok()?)?;
        if tag == IS_NULL && !tags.contains(&IS_UNDEFINED) {
            return Some(*held);
        }
        let held = *held;
        Some(self.b.ins().icmp_imm_u(IntCC::Equal, held, tag))
    }

    /// The index of `unit` when `held` is the value that stands for it, and else `index`.
    fn choose_unit(
        &mut self,
        members: &[(i64, &Type)],
        unit: &Type,
        (held, stands): (ir::Value, i64),
        index: ir::Value,
    ) -> ir::Value {
        let Some((at, _)) = members.iter().find(|(_, member)| *member == unit) else { return index };
        let is_unit = self.b.ins().icmp_imm_u(IntCC::Equal, held, stands);
        let at = self.int(types::I32, *at);
        self.b.ins().select(is_unit, at, index)
    }

    fn general_tag(&mut self, all: &[(i64, &Type)], reprs: &[Repr], parts: &[ir::Value]) -> Codegen<ir::Value> {
        let mut index = self.int(types::I32, 0);
        let mut pointers = Vec::new();
        let mut pointer_tag = 0;
        for (at, member) in all {
            let tag = self.position(reprs, member)?;
            if reprs[usize::try_from(tag).unwrap_or_default()] == Repr::Pointer {
                pointers.push((*at, *member));
                pointer_tag = tag;
                continue;
            }
            let holds = self.b.ins().icmp_imm_u(IntCC::Equal, parts[0], tag);
            let at = self.int(types::I32, *at);
            index = self.b.ins().select(holds, at, index);
        }
        if pointers.is_empty() {
            return Ok(index);
        }
        let (pointer, done) = (self.b.create_block(), self.b.create_block());
        let result = self.b.append_block_param(done, types::I32);
        let is_pointer = self.b.ins().icmp_imm_u(IntCC::Equal, parts[0], pointer_tag);
        self.b.ins().brif(is_pointer, pointer, &[], done, &[index.into()]);
        self.b.switch_to_block(pointer);
        let index = self.pointer_tag(&pointers, parts[1])?;
        self.b.ins().jump(done, &[index.into()]);
        self.b.switch_to_block(done);
        Ok(result)
    }

    /// The index of the member that `word` is among members held as pointers.
    fn pointer_tag(&mut self, members: &[(i64, &Type)], word: ir::Value) -> Codegen<ir::Value> {
        let (units, mut objects): (Vec<_>, Vec<_>) = members.iter().copied().partition(|(_, member)| is_unit(member));
        // `ptr`, or else an `Iterable`, is any object the others are not, and a class is told from its superclass.
        objects.sort_by_key(|(_, member)| self.depth(member));
        let (done, object) = (self.b.create_block(), self.b.create_block());
        let result = self.b.append_block_param(done, types::I32);
        if units.is_empty() {
            self.b.ins().jump(object, &[]);
        } else {
            let first = self.int(types::I32, units[0].0);
            let index = self.choose_unit(&units, &Type::Undefined, (word, UNDEFINED), first);
            let is_object = self.b.ins().icmp_imm_u(IntCC::UnsignedGreaterThan, word, UNDEFINED);
            self.b.ins().brif(is_object, object, &[], done, &[index.into()]);
        }
        self.b.switch_to_block(object);
        let index = self.object_tag(&objects, word)?;
        self.b.ins().jump(done, &[index.into()]);
        self.b.switch_to_block(done);
        Ok(result)
    }

    /// The index of the member an object is of, by its header when there are several.
    fn object_tag(&mut self, objects: &[(i64, &Type)], object: ir::Value) -> Codegen<ir::Value> {
        let Some(((first, _), rest)) = objects.split_first() else { return Ok(self.int(types::I32, 0)) };
        let mut index = self.int(types::I32, *first);
        if rest.is_empty() {
            return Ok(index);
        }
        let id = self.b.ins().load(types::I32, MemFlagsData::trusted(), object, 0);
        let promises = objects.iter().filter(|(_, member)| matches!(member, Type::Promise(_))).count();
        for (at, member) in rest {
            let is_member = match member {
                Type::Str => self.b.ins().icmp_imm_u(IntCC::Equal, id, STRING),
                Type::Symbol => self.b.ins().icmp_imm_u(IntCC::Equal, id, SYMBOL),
                Type::Array(element) => {
                    let array = self.array_type(element)?;
                    self.b.ins().icmp(IntCC::Equal, id, array)
                }
                Type::Struct(shape) => {
                    let key = self.cx.shapes[*shape as usize].key.clone();
                    self.is_instance(id, &key)?
                }
                Type::Promise(_) if promises == 1 => {
                    // It may have been made as one of a narrower value, so its own type does not tell it.
                    self.is_instance(id, ANY_PROMISE)?
                }
                Type::Promise(value) => {
                    let key = BuiltInLayout::promise(self.cx.ir, value).key;
                    self.is_instance(id, &key)?
                }
                other => return Err(self.error(format!("no header tells a {other} from the other members"))),
            };
            let at = self.int(types::I32, *at);
            index = self.b.ins().select(is_member, at, index);
        }
        Ok(index)
    }

    /// How many classes a member has above it, after `ptr` and `Iterable`.
    fn depth(&self, member: &Type) -> u32 {
        if *member == Type::Ptr {
            return 0;
        }
        if self.cx.ir.is_iterable(member) {
            return 1;
        }
        let mut depth = 2;
        let mut shape = if let Type::Struct(shape) = member { Some(*shape) } else { None };
        while let Some(id) = shape {
            depth += 1;
            shape = self.cx.ir.shapes[id as usize].extends;
        }
        depth
    }

    fn zeros(&mut self, parts: &[Part]) -> Parts {
        let zeros = parts.iter().map(|part| match part.scalar {
            Scalar::F32 => self.b.ins().f32const(0.0),
            Scalar::F64 => self.b.ins().f64const(0.0),
            scalar => self.int(clif(scalar), 0),
        });
        zeros.collect()
    }

    /// A scalar as a word of a payload: its bits, and zeros above them.
    fn word_from(&mut self, value: ir::Value) -> ir::Value {
        let ty = self.b.func.dfg.value_type(value);
        let bits = match ty {
            types::F64 => return self.b.ins().bitcast(types::I64, MemFlagsData::new(), value),
            types::F32 => self.b.ins().bitcast(types::I32, MemFlagsData::new(), value),
            _ => value,
        };
        if ty == types::I64 { bits } else { self.b.ins().uextend(types::I64, bits) }
    }

    /// The scalar in a word of a payload.
    fn scalar_from(&mut self, word: ir::Value, scalar: Scalar) -> ir::Value {
        match scalar {
            Scalar::I64 => word,
            Scalar::F64 => self.b.ins().bitcast(types::F64, MemFlagsData::new(), word),
            Scalar::F32 => {
                let bits = self.b.ins().ireduce(types::I32, word);
                self.b.ins().bitcast(types::F32, MemFlagsData::new(), bits)
            }
            scalar => self.b.ins().ireduce(clif(scalar), word),
        }
    }
}

/// The place of a scalar of a member among the scalars of a general union: the tag is the first one.
fn word_of(part: Part) -> usize {
    ((PAYLOAD_OFFSET + part.offset) / WORD) as usize
}
