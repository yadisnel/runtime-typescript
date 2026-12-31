//! The instructions on objects, arrays and module bindings, with the layouts.

use rtc_analysis::repr::Repr;
use rtc_codegen_common::data::frame_header;
use rtc_codegen_common::layout::{
    ARRAY_OF_STRINGS, BuiltInLayout, FieldLayout, Part, Pointer, ValueLayout, WORD, holds_pointer,
};
use rtc_codegen_common::objects::{
    ANY_PROMISE, ARRAY_SIZE, CAPACITY, ELEMENTS, LENGTH, UNDEFINED, VTABLE, region_argument,
};
use rtc_codegen_common::runtime::Runtime;
use rtc_codegen_common::shape_places;
use rtc_codegen_common::type_tables::runtime_errors;
use rtc_ir::inst::Region;
use rtc_ir::{Op, Type, Value};

use crate::func::{Codegen, FunctionCx, Parts};
use crate::insts::address_of;
use crate::module::Memory;
use crate::text::{Ty, Val};

/// A place in an object: the object, the address that its offset counts from, and what it is.
#[derive(Clone, Debug)]
struct Place {
    object: Val,
    address: Val,
    offset: u32,
    kind: Memory,
}

impl FunctionCx<'_, '_> {
    /// The instructions on objects, variables and unions, and those of `elements` after them.
    pub fn memory(&mut self, op: &Op, ty: &Type) -> Codegen<Parts> {
        match op {
            Op::Alloc { region, ty, capacity } => self.alloc(*region, ty, *capacity).map(|object| vec![object]),
            Op::FrameSpace(types) => {
                let size =
                    |ty: &Type| if let Type::Struct(shape) = ty { self.cx.shapes[*shape as usize].size } else { 0 };
                let size = types.iter().map(size).max().unwrap_or_default();
                Ok(vec![self.slot(size)])
            }
            Op::LoadField { object, field } => {
                let (object, field) = (self.one(*object), self.field(*object, *field)?);
                Ok(self.load_value(&field.value, (&object, field.offset), Memory::Field))
            }
            Op::HasField { object, field } => Ok(vec![self.has_field(*object, *field)?]),
            Op::StoreField { object, field, value, barrier } => {
                self.store_field((*object, *field), *value, *barrier)?;
                Ok(Vec::new())
            }
            Op::LoadGlobal(global) => {
                let (address, layout) = self.binding(*global);
                Ok(self.load_value(&layout, (&address, 0), Memory::Binding))
            }
            Op::StoreGlobal { global, value } => {
                let (address, layout) = self.binding(*global);
                let parts = self.parts(*value);
                self.store_value(&layout, &parts, (&address, 0), Memory::Binding);
                Ok(Vec::new())
            }
            Op::MakeUnion { union, member, value } => self.make_union(*union, *member, *value),
            Op::UnionPayload { value, member } => self.union_payload(*value, *member),
            Op::InstanceOf { value, shape } => {
                let id = self.header_type(*value);
                let key = self.cx.shapes[*shape as usize].key.clone();
                Ok(vec![self.instance_flag(&id, &key)])
            }
            Op::ShapeIndex { value, shapes } => Ok(vec![self.shape_index(*value, shapes)]),
            Op::PromiseOf { promise, value } => {
                let id = self.header_type(*promise);
                let key = value.as_ref().map_or_else(|| ANY_PROMISE.to_owned(), |value| format!("promise<{value}>"));
                Ok(vec![self.instance_flag(&id, &key)])
            }
            Op::ArrayOf { object, element } => Ok(vec![self.is_array_of(*object, element)]),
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
                return Ok(self.load_value(&layout, (&address, 0), Memory::Element));
            }
            Op::StoreElem { array, index, value, barrier } => {
                let layout = self.layout(&self.ty(*value)?);
                let address = self.element(*array, *index, layout.size);
                let place = Place { object: self.one(*array), address, offset: 0, kind: Memory::Element };
                self.store_in(&place, &layout, *value, *barrier)?;
            }
            Op::LoadBytes { ty, big, array, at } => {
                let address = self.element(*array, *at, 1);
                return Ok(vec![self.number_at(&address, ty, *big)]);
            }
            Op::StoreBytes { big, array, at, value } => {
                let address = self.element(*array, *at, 1);
                let value = self.one(*value);
                self.put_number(&address, value, *big);
            }
            Op::ArrayPush { array, value, barrier } => self.push(*array, *value, *barrier)?,
            Op::ArrayTruncate { array, length } => {
                let (array, length) = (self.one(*array), self.one(*length));
                self.store(&length, (&array, LENGTH), Memory::Length);
            }
            op => return self.calls(op, ty),
        }
        Ok(Vec::new())
    }

    /// The number of type `ty` whose bytes start at `address`, any one, the highest first when `big`.
    fn number_at(&mut self, address: &Val, ty: &Type, big: bool) -> Val {
        let (ty, kind) = (self.scalar(ty), Memory::Element as u32);
        let int = ty.as_int();
        let bits = self.give(int, format_args!("load {int}, {address}, align 1, !tbaa !{kind}"));
        // The machines that rt compiles for put the lowest first.
        let bits = if big { self.swap(&bits) } else { bits };
        if ty.is_float() { self.cast("bitcast", &bits, ty) } else { bits }
    }

    fn put_number(&mut self, address: &Val, value: Val, big: bool) {
        let bits = if value.ty.is_float() { self.cast("bitcast", &value, value.ty.as_int()) } else { value };
        let bits = if big { self.swap(&bits) } else { bits };
        self.run(format_args!("store {bits}, {address}, align 1, !tbaa !{}", Memory::Element as u32));
    }

    /// Whether the header of `object` is that of an array of `element`.
    fn is_array_of(&mut self, object: Value, element: &str) -> Val {
        let id = self.header_type(object);
        if element == Type::Str.to_string() {
            let test = self.compare_with("eq", &id, i64::from(ARRAY_OF_STRINGS));
            return self.flag(&test);
        }
        self.instance_flag(&id, &format!("array<{element}>"))
    }

    /// The layout of the field `field` of the object `object`.
    fn field(&self, object: Value, field: u32) -> Codegen<FieldLayout> {
        let Type::Struct(shape) = self.ty(object)? else { return Err(self.error("a field of what is not an object")) };
        Ok(self.cx.shapes[shape as usize].fields[field as usize].clone())
    }

    fn has_field(&mut self, object: Value, field: u32) -> Codegen<Val> {
        let field = self.field(object, field)?;
        let object = self.one(object);
        let (byte, mask) = field.presence.ok_or_else(|| self.error("the field is always present"))?;
        let bits = self.load(Ty::I8, (&object, byte), Memory::Field);
        let bit = self.binary_op("and", &bits, &Val::int(Ty::I8, i64::from(mask)));
        let test = self.compare_with("ne", &bit, 0);
        Ok(self.flag(&test))
    }

    fn store_field(&mut self, (target, field): (Value, u32), value: Value, barrier: bool) -> Codegen<()> {
        let field = self.field(target, field)?;
        let object = self.one(target);
        let place =
            Place { object: object.clone(), address: object.clone(), offset: field.offset, kind: Memory::Field };
        self.store_in(&place, &field.value, value, barrier)?;
        if let Some((byte, mask)) = field.presence {
            let bits = self.load(Ty::I8, (&object, byte), Memory::Field);
            let bits = self.binary_op("or", &bits, &Val::int(Ty::I8, i64::from(mask)));
            self.store(&bits, (&object, byte), Memory::Field);
        }
        Ok(())
    }

    /// Stores `value` in an object, after telling the collector about the pointers in it.
    fn store_in(&mut self, place: &Place, layout: &ValueLayout, value: Value, barrier: bool) -> Codegen<()> {
        let parts = self.parts(value);
        if barrier {
            for (part, word) in layout.parts.iter().zip(&parts) {
                let Some(pointer) = self.collected(layout, *part, &parts, word) else { continue };
                let field = self.at(&place.address, place.offset + part.offset);
                let field = self.word(&field);
                self.runtime(Runtime::WriteBarrier, &[place.object.clone(), field, pointer])?;
            }
        }
        self.store_value(layout, &parts, (&place.address, place.offset), place.kind);
        Ok(())
    }

    /// The pointer a value holds, or 0.
    fn pointer_in(&mut self, value: Value) -> Codegen<Val> {
        let layout = self.layout(&self.ty(value)?);
        let parts = self.parts(value);
        let mut out = Val::int(Ty::I64, 0);
        for (part, word) in layout.parts.iter().zip(&parts) {
            if let Some(pointer) = self.collected(&layout, *part, &parts, word) {
                out = self.binary_op("or", &out, &pointer);
            }
        }
        Ok(out)
    }

    /// The pointer in the word `word`, the part `part` of a value of parts `parts`: `null` for a union that holds
    /// something else, and none when it is never one.
    fn collected(&mut self, layout: &ValueLayout, part: Part, parts: &[Val], word: &Val) -> Option<Val> {
        match (part.pointer, &layout.repr) {
            (Pointer::No, _) => None,
            (Pointer::Ambiguous, Some(Repr::Union(members))) => {
                Some(self.pointer_or_null(members, &parts[0], part.offset - WORD, word))
            }
            _ => Some(word.clone()),
        }
    }

    /// The word at `at` of the payload of a union when its tag says it is a pointer, and else `null`.
    fn pointer_or_null(&mut self, members: &[Repr], tag: &Val, at: u32, word: &Val) -> Val {
        let mut pointer = Val::int(Ty::I64, 0);
        for (index, _) in (0_i64..).zip(members).filter(|(_, member)| holds_pointer(member, at)) {
            let holds = self.compare_with("eq", tag, index);
            pointer = self.select(&holds, word, &pointer);
        }
        pointer
    }

    fn alloc(&mut self, region: Region, ty: &Type, capacity: Option<Value>) -> Codegen<Val> {
        let shape = match (ty, capacity) {
            (Type::Struct(shape), _) => *shape as usize,
            (Type::Array(element), Some(capacity)) => return self.alloc_array(region, element, capacity),
            _ => return Err(self.error(format!("there are no objects of type {ty}"))),
        };
        let (key, size) = (self.cx.shapes[shape].key.clone(), self.cx.shapes[shape].size);
        let id = self.type_id(&key);
        let bytes = Val::int(Ty::I32, i64::from(size));
        let object = match region {
            Region::Stack => {
                let place = self.slot(size);
                self.frame_object(place, &id, size)
            }
            Region::Place => {
                let place = capacity.ok_or_else(|| self.error("`alloc_place` without a place"))?;
                let place = self.one(place);
                self.frame_object(place, &id, size)
            }
            Region::Arena => self.runtime_value(Runtime::AllocArena, &[id, bytes])?,
            Region::Heap => self.runtime_value(Runtime::AllocHeap, &[id, bytes])?,
            Region::Beside => {
                let held = capacity.ok_or_else(|| self.error("`alloc_beside` without the value it will hold"))?;
                let held = self.pointer_in(held)?;
                self.runtime_value(Runtime::AllocBeside, &[id, bytes, held])?
            }
        };
        if self.cx.ir.shapes[shape].vtable.is_some() {
            let vtable = address_of(&self.cx.import(&format!("rt.vtable.{key}")));
            self.store(&vtable, (&object, VTABLE), Memory::Field);
        }
        Ok(object)
    }

    /// An array of `element`; `capacity` is the value it will hold when it goes beside it.
    fn alloc_array(&mut self, region: Region, element: &Type, capacity: Value) -> Codegen<Val> {
        let id = self.array_type(element);
        if region == Region::Beside {
            // Its fields are zero: it has no elements and no room for any.
            let held = self.pointer_in(capacity)?;
            return self.runtime_value(Runtime::AllocBeside, &[id, Val::int(Ty::I32, i64::from(ARRAY_SIZE)), held]);
        }
        let (kind, size) = self.element_type(element);
        let region = Val::int(Ty::I8, region_argument(region));
        let capacity = self.one(capacity);
        self.runtime_value(Runtime::AllocArray, &[id, kind, size, capacity, region])
    }

    /// An object at `object`, in a frame: its header says that no collector manages it, and its fields are zero.
    fn frame_object(&mut self, object: Val, id: &Val, size: u32) -> Val {
        let id = self.cast("zext", id, Ty::I64);
        let header = self.binary_op("or", &id, &Val::int(Ty::I64, frame_header().cast_signed()));
        self.store(&header, (&object, 0), Memory::Header);
        for at in (WORD..size).step_by(WORD as usize) {
            self.store(&Val::int(Ty::I64, 0), (&object, at), Memory::Field);
        }
        object
    }

    /// The type id of the elements of an array and their size, as the runtime takes them.
    fn element_type(&self, element: &Type) -> (Val, Val) {
        let layout = self.layout(element);
        (Val::int(Ty::I32, i64::from(layout.element_kind())), Val::int(Ty::I32, i64::from(layout.size)))
    }

    pub fn array_length(&mut self, array: &Val) -> Val {
        self.load(Ty::I64, (array, LENGTH), Memory::Length)
    }

    /// The address of an element.
    fn element(&mut self, array: Value, index: Value, size: u32) -> Val {
        let (array, index) = (self.one(array), self.one(index));
        self.element_address(&array, &index, size)
    }

    fn element_address(&mut self, array: &Val, index: &Val, size: u32) -> Val {
        let elements = self.load(Ty::Ptr, (array, ELEMENTS), Memory::Elements);
        self.give(Ty::Ptr, format_args!("getelementptr inbounds [{size} x i8], {elements}, {index}"))
    }

    fn push(&mut self, array: Value, value: Value, barrier: bool) -> Codegen<()> {
        let ty = self.ty(value)?;
        let layout = self.layout(&ty);
        let array = self.one(array);
        let length = self.array_length(&array);
        let capacity = self.load(Ty::I64, (&array, CAPACITY), Memory::Length);
        let longer = self.binary_op("add", &length, &Val::int(Ty::I64, 1));
        let full = self.compare("sge", &length, &capacity);
        self.when(&full, |f| {
            let (kind, size) = f.element_type(&ty);
            f.runtime(Runtime::ArrayGrow, &[array.clone(), kind, size, longer.clone()]).map(drop)
        })?;
        let address = self.element_address(&array, &length, layout.size);
        let place = Place { object: array.clone(), address, offset: 0, kind: Memory::Element };
        self.store_in(&place, &layout, value, barrier)?;
        self.store(&longer, (&array, LENGTH), Memory::Length);
        Ok(())
    }

    /// The address of a module binding of this core.
    fn binding(&mut self, global: u32) -> (Val, ValueLayout) {
        let name = self.cx.binding(global);
        let of_thread = "llvm.threadlocal.address.p0";
        let of_thread = self.cx.intrinsic(of_thread, || format!("ptr @{of_thread}(ptr)"));
        let address = self.give(Ty::Ptr, format_args!("call ptr {of_thread}(ptr {name})"));
        (address, self.layout(&self.cx.ir.globals[global as usize].ty))
    }

    /// The id of the type of the arrays of `element`.
    pub fn array_type(&mut self, element: &Type) -> Val {
        match BuiltInLayout::array(self.cx.ir, element) {
            Some(layout) => self.type_id(&layout.key),
            None => Val::int(Ty::I32, i64::from(ARRAY_OF_STRINGS)),
        }
    }

    /// The id of the type `key`, which the program object has.
    pub fn type_id(&mut self, key: &str) -> Val {
        self.type_entry(key, 0)
    }

    fn type_entry(&mut self, key: &str, at: u32) -> Val {
        let entry = Val::new(Ty::Ptr, self.cx.import(&format!("rt.type.{key}")));
        self.load_fixed(Ty::I32, (&entry, at))
    }

    /// The type id in the header of an object.
    pub fn header_type(&mut self, object: Value) -> Val {
        let object = self.one(object);
        self.load(Ty::I32, (&object, 0), Memory::Header)
    }

    /// Whether `id` is the type `key` or a subclass of it.
    pub fn is_instance(&mut self, id: &Val, key: &str) -> Val {
        let (first, span) = (self.type_entry(key, 0), self.type_entry(key, 4));
        let distance = self.binary_op("sub", id, &first);
        let own = self.compare("ult", &distance, &span);
        let Some(made) = runtime_errors(key) else { return own };
        let distance = self.binary_op("sub", id, &Val::int(Ty::I32, i64::from(made.start)));
        let by_runtime = self.compare_with("ult", &distance, i64::from(made.end - made.start));
        self.binary_op("or", &own, &by_runtime)
    }

    /// The same as a `boolean` of the program.
    fn instance_flag(&mut self, id: &Val, key: &str) -> Val {
        let test = self.is_instance(id, key);
        self.flag(&test)
    }

    /// The place in `shapes` of the shape of an object, which its table has.
    fn shape_index(&mut self, value: Value, shapes: &[u32]) -> Val {
        let table = Val::new(Ty::Ptr, self.cx.import(&shape_places::name(&shape_places::keys(self.cx.ir, shapes))));
        let id = self.header_type(value);
        let first = self.load_fixed(Ty::I32, (&table, 0));
        let count = self.load_fixed(Ty::I32, (&table, shape_places::COUNT));
        let distance = self.binary_op("sub", &id, &first);
        // The place after the last one is for an object of none.
        let distance = self.intrinsic("llvm.umin", &[&distance, &count]);
        let distance = self.cast("zext", &distance, Ty::I64);
        let place = self.give(Ty::Ptr, format_args!("getelementptr inbounds i16, {table}, {distance}"));
        let place = self.load_fixed(Ty::I16, (&place, shape_places::PLACES));
        self.cast("zext", &place, Ty::I32)
    }

    /// The object `value`, which throws when it is not of the class of the shape or of a subclass.
    fn checked_cast(&mut self, value: Value, shape: u32) -> Codegen<Parts> {
        let key = self.cx.shapes[shape as usize].key.clone();
        let object = self.one(value);
        let (loaded, none, checked) = (self.block(), self.block(), self.block());
        let id = self.param(checked, Ty::I32);
        let is_object = self.compare_with("ugt", &object, UNDEFINED);
        self.branch(&is_object, loaded, none, false);
        self.go_on_in(none);
        self.go(checked, vec![Val::int(Ty::I32, 0)]);
        self.go_on_in(loaded);
        let header = self.load(Ty::I32, (&object, 0), Memory::Header);
        self.go(checked, vec![header]);
        self.go_on_in(checked);
        let is_of = self.is_instance(&id, &key);
        let is_other = self.binary_op("xor", &is_of, &Val::new(Ty::I1, "true"));
        self.when(&is_other, |f| {
            let expected = f.type_id(&key);
            f.runtime(Runtime::CheckedCastFail, &[expected, id.clone()])?;
            f.never();
            Ok(())
        })?;
        Ok(vec![object])
    }
}
