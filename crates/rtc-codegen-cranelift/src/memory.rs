//! The instructions on objects, arrays and module bindings, with the layouts.

use rtc_analysis::repr::Repr;
use rtc_codegen_common::data::frame_header;
use rtc_codegen_common::layout::{ARRAY_OF_STRINGS, BuiltInLayout, Part, Pointer, ValueLayout, WORD, holds_pointer};
use rtc_codegen_common::objects::{
    ANY_PROMISE, ARRAY_SIZE, CAPACITY, ELEMENTS, LENGTH, UNDEFINED, VTABLE, region_argument,
};
use rtc_codegen_common::runtime::Runtime;
use rtc_codegen_common::shape_places;
use rtc_codegen_common::type_tables::runtime_errors;
use rtc_cranelift::ir::condcodes::IntCC;
use rtc_cranelift::ir::{self, InstBuilder, MemFlagsData, SourceLoc, types};
use rtc_ir::inst::Region;
use rtc_ir::{Op, Type, Value};

use crate::func::{Codegen, FunctionCx, Parts, WORD_PART};

/// The access to a number that starts at any byte.
const UNALIGNED: MemFlagsData = MemFlagsData::new().with_notrap();
/// A place in an object: the object and the address the value goes to.
#[derive(Clone, Copy)]
struct Place {
    object: ir::Value,
    address: ir::Value,
    offset: u32,
}

impl FunctionCx<'_, '_> {
    fn store_elem(&mut self, (array, index): (Value, Value), value: Value, barrier: bool) -> Codegen<()> {
        let layout = self.layout(&self.ty(value)?);
        let address = self.element(array, index, layout.size);
        let place = Place { object: self.one(array), address, offset: 0 };
        self.store(place, &layout, value, barrier)
    }

    /// The instructions on objects, variables and unions, and those of `elements` after them.
    pub fn memory(&mut self, op: &Op, ty: &Type) -> Codegen<Parts> {
        match op {
            Op::Alloc { region, ty, capacity } => self.alloc(*region, ty, *capacity).map(|object| vec![object]),
            Op::FrameSpace(types) => {
                let size =
                    |ty: &Type| if let Type::Struct(shape) = ty { self.cx.shapes[*shape as usize].size } else { 0 };
                let size = types.iter().map(size).max().unwrap_or_default();
                Ok(vec![self.slot(size).1])
            }
            Op::LoadField { object, field } => {
                let (object, field) = (self.one(*object), self.field(*object, *field)?);
                Ok(self.load_value(&field.value, object, field.offset))
            }
            Op::HasField { object, field } => Ok(vec![self.has_field(*object, *field)?]),
            Op::StoreField { object, field, value, barrier } => {
                self.store_field(*object, *field, *value, *barrier)?;
                Ok(Vec::new())
            }
            Op::LoadGlobal(global) => {
                let (address, layout) = self.binding(*global)?;
                Ok(self.load_value(&layout, address, 0))
            }
            Op::StoreGlobal { global, value } => {
                let (address, layout) = self.binding(*global)?;
                let parts = self.parts(*value);
                self.store_value(&layout, &parts, address, 0);
                Ok(Vec::new())
            }
            Op::MakeUnion { union, member, value } => self.make_union(*union, *member, *value),
            Op::UnionPayload { value, member } => self.union_payload(*value, *member),
            Op::InstanceOf { value, shape } => self.instance_of(*value, *shape),
            Op::ShapeIndex { value, shapes } => self.shape_index(*value, shapes),
            Op::PromiseOf { promise, value } => {
                let id = self.header_type(*promise);
                let key = value.as_ref().map_or_else(|| ANY_PROMISE.to_owned(), |value| format!("promise<{value}>"));
                Ok(vec![self.is_instance(id, &key)?])
            }
            Op::ArrayOf { object, element } => Ok(vec![self.is_array_of(*object, element)?]),
            Op::CheckedCast { value, shape } => self.checked_cast(*value, *shape),
            op => self.elements(op, ty),
        }
    }

    /// The instructions on the elements of an array, and those of `calls` after them.
    fn elements(&mut self, op: &Op, ty: &Type) -> Codegen<Parts> {
        match op {
            Op::LoadElem { array, index } => {
                let layout = self.layout(ty);
                let address = self.element(*array, *index, layout.size);
                Ok(self.load_value(&layout, address, 0))
            }
            Op::StoreElem { array, index, value, barrier } => {
                self.store_elem((*array, *index), *value, *barrier)?;
                Ok(Vec::new())
            }
            Op::LoadBytes { ty, big, array, at } => {
                let address = self.element(*array, *at, 1);
                Ok(vec![self.number_at(address, ty, *big)])
            }
            Op::StoreBytes { big, array, at, value } => {
                let address = self.element(*array, *at, 1);
                self.put_number(address, self.one(*value), *big);
                Ok(Vec::new())
            }
            Op::ArrayPush { array, value, barrier } => {
                self.push(*array, *value, *barrier)?;
                Ok(Vec::new())
            }
            Op::ArrayTruncate { array, length } => {
                self.set_length(self.one(*array), self.one(*length));
                Ok(Vec::new())
            }
            op => self.calls(op, ty),
        }
    }

    /// The number of type `ty` whose bytes start at `address`, the highest first when `big`.
    fn number_at(&mut self, address: ir::Value, ty: &Type, big: bool) -> ir::Value {
        let ty = self.scalar(ty);
        let bits = self.b.ins().load(ty.as_int(), UNALIGNED, address, 0);
        let bits = self.in_order(bits, big);
        if ty.is_float() { self.b.ins().bitcast(ty, MemFlagsData::new(), bits) } else { bits }
    }

    fn put_number(&mut self, address: ir::Value, value: ir::Value, big: bool) {
        let ty = self.type_of(value);
        let bits = if ty.is_float() { self.b.ins().bitcast(ty.as_int(), MemFlagsData::new(), value) } else { value };
        let bits = self.in_order(bits, big);
        self.b.ins().store(UNALIGNED, bits, address, 0);
    }

    /// The bytes of an integer in the opposite order when `big`: the machines that rt compiles for put the lowest first.
    fn in_order(&mut self, bits: ir::Value, big: bool) -> ir::Value {
        if big && self.type_of(bits).bits() > 8 { self.b.ins().bswap(bits) } else { bits }
    }

    /// Whether the header of `object` is that of an array of `element`.
    fn is_array_of(&mut self, object: Value, element: &str) -> Codegen<ir::Value> {
        let id = self.header_type(object);
        if element == Type::Str.to_string() {
            return Ok(self.b.ins().icmp_imm_u(IntCC::Equal, id, i64::from(ARRAY_OF_STRINGS)));
        }
        self.is_instance(id, &format!("array<{element}>"))
    }

    /// The layout of the field `field` of the object `object`.
    fn field(&self, object: Value, field: u32) -> Codegen<rtc_codegen_common::layout::FieldLayout> {
        let Type::Struct(shape) = self.ty(object)? else { return Err(self.error("a field of what is not an object")) };
        Ok(self.cx.shapes[shape as usize].fields[field as usize].clone())
    }

    fn has_field(&mut self, object: Value, field: u32) -> Codegen<ir::Value> {
        let field = self.field(object, field)?;
        let object = self.one(object);
        let (byte, mask) = field.presence.ok_or_else(|| self.error("the field is always present"))?;
        let bits = self.b.ins().uload8(types::I32, MemFlagsData::trusted(), object, offset(byte));
        let bit = self.b.ins().band_imm_u(bits, i64::from(mask));
        Ok(self.b.ins().icmp_imm_u(IntCC::NotEqual, bit, 0))
    }

    fn store_field(&mut self, target: Value, field: u32, value: Value, barrier: bool) -> Codegen<()> {
        let field = self.field(target, field)?;
        let object = self.one(target);
        self.store(Place { object, address: object, offset: field.offset }, &field.value, value, barrier)?;
        if let Some((byte, mask)) = field.presence {
            let bits = self.b.ins().load(types::I8, MemFlagsData::trusted(), object, offset(byte));
            let bits = self.b.ins().bor_imm_u(bits, i64::from(mask));
            self.b.ins().store(MemFlagsData::trusted(), bits, object, offset(byte));
        }
        Ok(())
    }

    /// Stores `value` in an object, after telling the collector about the pointers in it.
    fn store(&mut self, place: Place, layout: &ValueLayout, value: Value, barrier: bool) -> Codegen<()> {
        let parts = self.parts(value);
        if barrier {
            for (part, word) in layout.parts.iter().zip(&parts) {
                let Some(pointer) = self.collected(layout, *part, &parts, *word) else { continue };
                let field = self.b.ins().iadd_imm_s(place.address, i64::from(place.offset + part.offset));
                self.runtime(Runtime::WriteBarrier, &[place.object, field, pointer])?;
            }
        }
        self.store_value(layout, &parts, place.address, place.offset);
        Ok(())
    }

    /// The pointer a value holds, or 0.
    fn pointer_in(&mut self, value: Value) -> Codegen<ir::Value> {
        let ty = self.ty(value)?;
        let layout = self.layout(&ty);
        let parts = self.parts(value);
        let mut out = self.int(types::I64, 0);
        for (part, word) in layout.parts.iter().zip(&parts) {
            if let Some(pointer) = self.collected(&layout, *part, &parts, *word) {
                out = self.b.ins().bor(out, pointer);
            }
        }
        Ok(out)
    }

    /// The pointer in the word `word`, the part `part` of a value of parts `parts`: `null` for a union that holds
    /// something else, and none when it is never one.
    fn collected(
        &mut self,
        layout: &ValueLayout,
        part: Part,
        parts: &[ir::Value],
        word: ir::Value,
    ) -> Option<ir::Value> {
        match (part.pointer, &layout.repr) {
            (Pointer::No, _) => None,
            (Pointer::Ambiguous, Some(Repr::Union(members))) => {
                Some(self.pointer_or_null(members, parts[0], part.offset - WORD, word))
            }
            _ => Some(word),
        }
    }

    /// The word at `at` of the payload of a union when its tag says it is a pointer, and else `null`.
    fn pointer_or_null(&mut self, members: &[Repr], tag: ir::Value, at: u32, word: ir::Value) -> ir::Value {
        let null = self.int(types::I64, 0);
        let mut pointer = null;
        for (index, _) in (0_i64..).zip(members).filter(|(_, member)| holds_pointer(member, at)) {
            let holds = self.b.ins().icmp_imm_u(IntCC::Equal, tag, index);
            pointer = self.b.ins().select(holds, word, pointer);
        }
        pointer
    }

    fn alloc(&mut self, region: Region, ty: &Type, capacity: Option<Value>) -> Codegen<ir::Value> {
        let shape = match (ty, capacity) {
            (Type::Struct(shape), _) => *shape as usize,
            (Type::Array(element), Some(held)) if region == Region::Beside => {
                // Its fields are zero: it has no elements and no room for any.
                let (id, size) = (self.array_type(element)?, self.int(types::I32, i64::from(ARRAY_SIZE)));
                let held = self.pointer_in(held)?;
                return self.runtime_value(Runtime::AllocBeside, &[id, size, held]);
            }
            (Type::Array(element), Some(capacity)) => {
                let id = self.array_type(element)?;
                let (kind, size) = self.element_type(element);
                let region = self.int(types::I8, region_argument(region));
                let capacity = self.one(capacity);
                return self.runtime_value(Runtime::AllocArray, &[id, kind, size, capacity, region]);
            }
            _ => return Err(self.error(format!("there are no objects of type {ty}"))),
        };
        let (key, size) = (self.cx.shapes[shape].key.clone(), self.cx.shapes[shape].size);
        let id = self.type_id(&key)?;
        let object = match region {
            Region::Stack => {
                let (slot, place) = self.slot(size);
                let made = self.frame_object(place, id, size);
                self.in_frame.insert(place, (slot, made));
                place
            }
            Region::Place => {
                let place = capacity.ok_or_else(|| self.error("`alloc_place` without a place"))?;
                let place = self.one(place);
                self.frame_object(place, id, size);
                place
            }
            Region::Arena | Region::Heap => {
                let size = self.int(types::I32, i64::from(size));
                let function = if region == Region::Arena { Runtime::AllocArena } else { Runtime::AllocHeap };
                self.runtime_value(function, &[id, size])?
            }
            Region::Beside => {
                let size = self.int(types::I32, i64::from(size));
                let held = capacity.ok_or_else(|| self.error("`alloc_beside` without the value it will hold"))?;
                let held = self.pointer_in(held)?;
                self.runtime_value(Runtime::AllocBeside, &[id, size, held])?
            }
        };
        if self.cx.ir.shapes[shape].vtable.is_some() {
            let vtable = self.cx.import(&format!("rt.vtable.{key}"))?;
            let vtable = self.address(vtable);
            self.b.ins().store(MemFlagsData::trusted(), vtable, object, offset(VTABLE));
        }
        Ok(object)
    }

    /// An object at `object`, in a frame: its header says that no collector manages it, and its fields are zero.
    /// Gives the number of the place of the source of the store of the header.
    fn frame_object(&mut self, object: ir::Value, id: ir::Value, size: u32) -> u32 {
        let id = self.b.ins().uextend(types::I64, id);
        let header = self.b.ins().bor_imm_s(id, frame_header().cast_signed());
        let (own, after) = self.cx.mark();
        self.b.set_srcloc(SourceLoc::new(own));
        self.b.ins().store(MemFlagsData::trusted(), header, object, 0);
        self.b.set_srcloc(SourceLoc::new(after));
        let zero = self.int(types::I64, 0);
        for at in (WORD..size).step_by(WORD as usize) {
            self.b.ins().store(MemFlagsData::trusted(), zero, object, offset(at));
        }
        own
    }

    /// The type id of the elements of an array and their size, as the runtime takes them.
    fn element_type(&mut self, element: &Type) -> (ir::Value, ir::Value) {
        let layout = self.layout(element);
        let kind = self.int(types::I32, i64::from(layout.element_kind()));
        (kind, self.int(types::I32, i64::from(layout.size)))
    }

    pub fn array_length(&mut self, array: ir::Value) -> ir::Value {
        self.load(WORD_PART, array, LENGTH)
    }

    /// The address of an element.
    fn element(&mut self, array: Value, index: Value, size: u32) -> ir::Value {
        let (array, index) = (self.one(array), self.one(index));
        self.element_address(array, index, size)
    }

    fn element_address(&mut self, array: ir::Value, index: ir::Value, size: u32) -> ir::Value {
        let elements = self.load(WORD_PART, array, ELEMENTS);
        let start = self.b.ins().imul_imm_s(index, i64::from(size));
        self.b.ins().iadd(elements, start)
    }

    fn push(&mut self, array: Value, value: Value, barrier: bool) -> Codegen<()> {
        let ty = self.ty(value)?;
        let layout = self.layout(&ty);
        let array = self.one(array);
        let length = self.array_length(array);
        let capacity = self.load(WORD_PART, array, CAPACITY);
        let longer = self.b.ins().iadd_imm_s(length, 1);
        let full = self.b.ins().icmp(IntCC::SignedGreaterThanOrEqual, length, capacity);
        self.when(full, |f| {
            let (kind, size) = f.element_type(&ty);
            f.runtime(Runtime::ArrayGrow, &[array, kind, size, longer]).map(drop)
        })?;
        let address = self.element_address(array, length, layout.size);
        self.store(Place { object: array, address, offset: 0 }, &layout, value, barrier)?;
        self.set_length(array, longer);
        Ok(())
    }

    fn set_length(&mut self, array: ir::Value, length: ir::Value) {
        self.b.ins().store(MemFlagsData::trusted(), length, array, offset(LENGTH));
    }

    /// The address of a module binding of this core.
    fn binding(&mut self, global: u32) -> Codegen<(ir::Value, ValueLayout)> {
        let id = self.cx.global(global)?;
        let symbol = self.data(id);
        let address = self.b.ins().tls_value(types::I64, symbol);
        Ok((address, self.layout(&self.cx.ir.globals[global as usize].ty)))
    }

    /// The id of the type of the arrays of `element`.
    pub fn array_type(&mut self, element: &Type) -> Codegen<ir::Value> {
        match BuiltInLayout::array(self.cx.ir, element) {
            Some(layout) => self.type_id(&layout.key),
            None => Ok(self.int(types::I32, i64::from(ARRAY_OF_STRINGS))),
        }
    }

    /// The id of the type `key`, which the program object has.
    pub fn type_id(&mut self, key: &str) -> Codegen<ir::Value> {
        self.type_entry(key, 0)
    }

    fn type_entry(&mut self, key: &str, at: i32) -> Codegen<ir::Value> {
        let entry = self.cx.import(&format!("rt.type.{key}"))?;
        let entry = self.address(entry);
        let constant = MemFlagsData::trusted().with_readonly(true).with_can_move(true);
        Ok(self.b.ins().load(types::I32, constant, entry, at))
    }

    /// The type id in the header of an object.
    pub fn header_type(&mut self, object: Value) -> ir::Value {
        let object = self.one(object);
        self.b.ins().load(types::I32, MemFlagsData::trusted(), object, 0)
    }

    /// Whether `id` is the type `key` or a subclass of it.
    pub fn is_instance(&mut self, id: ir::Value, key: &str) -> Codegen<ir::Value> {
        let (first, span) = (self.type_entry(key, 0)?, self.type_entry(key, 4)?);
        let distance = self.b.ins().isub(id, first);
        let own = self.b.ins().icmp(IntCC::UnsignedLessThan, distance, span);
        let Some(made) = runtime_errors(key) else { return Ok(own) };
        let distance = self.b.ins().iadd_imm_s(id, -i64::from(made.start));
        let by_runtime = self.b.ins().icmp_imm_u(IntCC::UnsignedLessThan, distance, i64::from(made.end - made.start));
        Ok(self.b.ins().bor(own, by_runtime))
    }

    fn instance_of(&mut self, value: Value, shape: u32) -> Codegen<Parts> {
        let id = self.header_type(value);
        let key = self.cx.shapes[shape as usize].key.clone();
        Ok(vec![self.is_instance(id, &key)?])
    }

    /// The place in `shapes` of the shape of an object, which its table has.
    fn shape_index(&mut self, value: Value, shapes: &[u32]) -> Codegen<Parts> {
        let table = self.cx.import(&shape_places::name(&shape_places::keys(self.cx.ir, shapes)))?;
        let table = self.address(table);
        let id = self.header_type(value);
        let constant = MemFlagsData::trusted().with_readonly(true).with_can_move(true);
        let first = self.b.ins().load(types::I32, constant, table, 0);
        let count = self.b.ins().load(types::I32, constant, table, offset(shape_places::COUNT));
        let distance = self.b.ins().isub(id, first);
        // The place after the last one is for an object of none.
        let distance = self.b.ins().umin(distance, count);
        let distance = self.b.ins().uextend(types::I64, distance);
        let twice = self.b.ins().ishl_imm_s(distance, 1);
        let place = self.b.ins().iadd(table, twice);
        let place = self.b.ins().load(
            types::I16,
            MemFlagsData::trusted().with_readonly(true),
            place,
            offset(shape_places::PLACES),
        );
        Ok(vec![self.b.ins().uextend(types::I32, place)])
    }

    /// The object `value`, which throws when it is not of the class of the shape or of a subclass.
    fn checked_cast(&mut self, value: Value, shape: u32) -> Codegen<Parts> {
        let key = self.cx.shapes[shape as usize].key.clone();
        let object = self.one(value);
        let (loaded, checked) = (self.b.create_block(), self.b.create_block());
        let id = self.b.append_block_param(checked, types::I32);
        let is_object = self.b.ins().icmp_imm_u(IntCC::UnsignedGreaterThan, object, UNDEFINED);
        let none = self.int(types::I32, 0);
        self.b.ins().brif(is_object, loaded, &[], checked, &[none.into()]);
        self.b.switch_to_block(loaded);
        let header = self.b.ins().load(types::I32, MemFlagsData::trusted(), object, 0);
        self.b.ins().jump(checked, &[header.into()]);
        self.b.switch_to_block(checked);
        let is_of = self.is_instance(id, &key)?;
        let is_other = self.b.ins().bxor_imm_u(is_of, 1);
        self.when(is_other, |f| {
            let expected = f.type_id(&key)?;
            f.runtime(Runtime::CheckedCastFail, &[expected, id])?;
            f.never();
            Ok(())
        })?;
        Ok(vec![object])
    }
}

/// An offset as the instructions take it.
fn offset(at: u32) -> i32 {
    i32::try_from(at).unwrap_or(i32::MAX)
}
