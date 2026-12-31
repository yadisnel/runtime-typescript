//! The types of the program for a debugger: how the values and the objects `contracts/layouts.md`
//! are in memory, with the names of TypeScript. The scripts of `toolchain/debug` print them.

use std::collections::HashMap;

use rt_dwarf::constants as dw;
use rt_dwarf::write::{AttributeValue, DwarfUnit, UnitEntryId};
use rtc_analysis::repr::Repr;
use rtc_ir::{Module, Signature, Type};

use crate::dwarf::numbers::alias;
use crate::layout::{self, PAYLOAD_OFFSET, ShapeLayout, ValueLayout, WORD, is_unit};
use crate::names::symbol;

/// The parts of a string, an array and a promise: name, offset and type.
const STRING: [(&str, u32, Plain); 4] =
    [("byteLength", 8, Plain::U32), ("length", 12, Plain::U32), ("flags", 16, Plain::U32), ("bytes", 32, Plain::Bytes)];
const ARRAY: [(&str, u32, Plain); 2] = [("length", 8, Plain::I64), ("capacity", 16, Plain::I64)];
const ELEMENTS: u32 = 24;
const PROMISE: [(&str, u32, Plain); 2] =
    [("state", layout::PROMISE_STATE, Plain::U32), ("reason", layout::PROMISE_REASON, Plain::Object)];
const OBJECT: [(&str, u32, Plain); 1] = [("type", 0, Plain::U32)];
/// The bytes of a string, a promise and the smallest object before what they hold.
const ARRAY_SIZE: u32 = 32;
const HEADER_SIZE: u32 = 8;

/// The types that no type of the program gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Plain {
    U32,
    I64,
    /// Bytes without an end.
    Bytes,
    Object,
}

/// The entries of the types of a module, made when something names them.
pub(super) struct Types<'a> {
    module: &'a Module,
    shapes: Vec<ShapeLayout>,
    known: HashMap<Type, Option<UnitEntryId>>,
    plain: HashMap<Plain, UnitEntryId>,
}

/// The way a type is written in TypeScript.
fn text(module: &Module, ty: &Type) -> String {
    let named = |name: &str| name.to_owned();
    match ty {
        Type::I1 => named("boolean"),
        Type::I8 => named("u8"),
        Type::I16 => named("i16"),
        Type::I32 => named("i32"),
        Type::U32 => named("u32"),
        Type::I64 => named("i64"),
        Type::U64 => named("u64"),
        Type::F32 => named("f32"),
        Type::F64 => named("number"),
        Type::Ptr => named("object"),
        Type::RawPtr => named("address"),
        Type::Str => named("string"),
        Type::BigInt => named("bigint"),
        Type::Decimal => named("decimal"),
        Type::Symbol => named("symbol"),
        Type::Null => named("null"),
        Type::Undefined => named("undefined"),
        Type::Void => named("void"),
        Type::Struct(shape) => symbol(&module.shapes[*shape as usize].name),
        Type::Union(union) => joined(module, module.unions[*union as usize].iter()),
        Type::Array(element) => match &**element {
            Type::Union(_) | Type::Closure(_) => format!("({})[]", text(module, element)),
            element => format!("{}[]", text(module, element)),
        },
        Type::Closure(signature) => {
            let Signature { params, ret, .. } = &**signature;
            let (plain, rest) = params.split_at(signature.plain());
            let (this, plain) = plain.split_at(usize::from(signature.receiver));
            let this = this.iter().map(|ty| format!("this: {}", text(module, ty)));
            let plain = this.chain(plain.iter().map(|ty| text(module, ty)));
            let params: Vec<String> = plain.chain(rest.iter().map(|ty| format!("...{}", text(module, ty)))).collect();
            format!("({}) => {}", params.join(", "), text(module, ret))
        }
        Type::Promise(value) => format!("Promise<{}>", text(module, value)),
    }
}

/// The members of a union.
fn joined<'t>(module: &Module, members: impl Iterator<Item = &'t Type>) -> String {
    let texts = members.map(|member| match member {
        Type::Closure(_) => format!("({})", text(module, member)),
        member => text(module, member),
    });
    texts.collect::<Vec<_>>().join(" | ")
}

/// The type of the word that has a `bigint`, `null` or `undefined`. `lldb` gives a base type the name that C has for it,
/// and keeps the name of a typedef, so these are typedefs.
fn word(ty: &Type) -> Option<Type> {
    match ty {
        Type::BigInt => Some(Type::I64),
        Type::Null | Type::Undefined => Some(Type::RawPtr),
        _ => None,
    }
}

impl<'a> Types<'a> {
    pub(super) fn new(module: &'a Module) -> Self {
        let shapes = (0..).zip(&module.shapes).map(|(id, _)| ShapeLayout::of(module, id)).collect();
        Self { module, shapes, known: HashMap::new(), plain: HashMap::new() }
    }

    pub(super) fn shapes(&self) -> &[ShapeLayout] {
        &self.shapes
    }

    /// The entry of `ty`; none for `void`.
    pub(super) fn of(&mut self, out: &mut DwarfUnit, ty: &Type) -> Option<UnitEntryId> {
        if let Some(known) = self.known.get(ty) {
            return *known;
        }
        let name = text(self.module, ty);
        let scalar = |encoding| Some((encoding, ValueLayout::of(self.module, ty).size));
        let base = match ty {
            Type::Void => {
                self.known.insert(ty.clone(), None);
                return None;
            }
            Type::I1 => scalar(dw::DW_ATE_boolean),
            Type::I8 | Type::U32 | Type::U64 => scalar(dw::DW_ATE_unsigned),
            Type::I16 | Type::I32 | Type::I64 => scalar(dw::DW_ATE_signed),
            Type::F32 | Type::F64 => scalar(dw::DW_ATE_float),
            Type::RawPtr => scalar(dw::DW_ATE_address),
            _ => None,
        };
        if let Some((encoding, size)) = base {
            let entry = base_type(out, &name, encoding, size);
            self.known.insert(ty.clone(), Some(entry));
            return Some(entry);
        }
        if let Some(word) = word(ty) {
            let entry = self.renamed(out, &name, &word);
            self.known.insert(ty.clone(), Some(entry));
            return Some(entry);
        }
        // An object can lead to itself, so its entry is known before its fields are.
        let tag = match (ty, ValueLayout::of(self.module, ty).repr) {
            (Type::Closure(_), _) | (_, Some(Repr::Optional(_) | Repr::Union(_))) => dw::DW_TAG_structure_type,
            (Type::Union(_), _) => dw::DW_TAG_typedef,
            _ => dw::DW_TAG_pointer_type,
        };
        let entry = new(out, tag);
        self.known.insert(ty.clone(), Some(entry));
        if tag == dw::DW_TAG_pointer_type {
            set(out, entry, dw::DW_AT_byte_size, AttributeValue::Udata(WORD.into()));
            let object = self.object(out, ty, &name);
            set(out, entry, dw::DW_AT_type, AttributeValue::UnitRef(object));
        } else {
            set_name(out, entry, &name);
            self.value(out, ty, entry);
        }
        Some(entry)
    }

    /// Gives the type of the objects of `ty` the name that the unit of the program has for its number.
    pub(super) fn numbered(&mut self, out: &mut DwarfUnit, ty: &Type) {
        if let Some(name) = alias(self.module, ty) {
            self.renamed(out, &name, ty);
        }
    }

    /// A type with another name for the values of `ty`.
    fn renamed(&mut self, out: &mut DwarfUnit, name: &str, ty: &Type) -> UnitEntryId {
        let entry = new(out, dw::DW_TAG_typedef);
        set_name(out, entry, name);
        if let Some(ty) = self.of(out, ty) {
            set(out, entry, dw::DW_AT_type, AttributeValue::UnitRef(ty));
        }
        entry
    }

    /// Fills the entry of a closure or of a union.
    fn value(&mut self, out: &mut DwarfUnit, ty: &Type, entry: UnitEntryId) {
        let held = ValueLayout::of(self.module, ty);
        let module = self.module;
        let members = if let Type::Union(union) = ty { &*module.unions[*union as usize] } else { &[] };
        match held.repr {
            Some(Repr::Closure) if members.is_empty() => {
                set(out, entry, dw::DW_AT_byte_size, AttributeValue::Udata(held.size.into()));
                for (name, offset) in [("code", 0), ("environment", WORD)] {
                    self.plain_member(out, entry, (name, offset, Plain::Object));
                }
            }
            Some(Repr::Optional(_)) => {
                set(out, entry, dw::DW_AT_byte_size, AttributeValue::Udata(held.size.into()));
                let tags = ["value", "null", "undefined"].map(str::to_owned);
                tag(out, entry, &tags);
                if let Some(value) = members.iter().find(|member| !is_unit(member)) {
                    let offset = held.parts.get(1).map_or(PAYLOAD_OFFSET, |part| part.offset);
                    self.member(out, entry, "value", offset, value);
                }
            }
            Some(Repr::Union(reprs)) => {
                set(out, entry, dw::DW_AT_byte_size, AttributeValue::Udata(held.size.into()));
                self.payload(out, entry, members, &reprs);
            }
            _ => {
                // The object tells the member, or the members are held in the same way.
                let mut values = members.iter().filter(|member| !is_unit(member));
                let one = match (values.next(), values.next()) {
                    (Some(one), None) => one.clone(),
                    (Some(one), Some(_)) if !matches!(held.repr, Some(Repr::Pointer)) => one.clone(),
                    _ => Type::Ptr,
                };
                if let Some(one) = self.of(out, &one) {
                    set(out, entry, dw::DW_AT_type, AttributeValue::UnitRef(one));
                }
            }
        }
    }

    /// The tag and the payload of a general union, whose members are held as `reprs`.
    fn payload(&mut self, out: &mut DwarfUnit, entry: UnitEntryId, members: &[Type], reprs: &[Repr]) {
        let module = self.module;
        let held = |repr: &Repr| -> Vec<&Type> {
            members.iter().filter(|member| layout::repr(module, member).as_ref() == Some(repr)).collect()
        };
        let ways: Vec<Vec<&Type>> = reprs.iter().map(held).collect();
        let names: Vec<String> = ways.iter().map(|way| joined(module, way.iter().copied())).collect();
        tag(out, entry, &names);
        let payload = new(out, dw::DW_TAG_union_type);
        for (way, name) in ways.iter().zip(&names) {
            let ty = if let [one] = way[..] { one } else { &Type::Ptr };
            self.member(out, payload, name, 0, ty);
        }
        let member = member(out, entry, "value", PAYLOAD_OFFSET);
        set(out, member, dw::DW_AT_type, AttributeValue::UnitRef(payload));
    }

    /// The object that a value of type `ty` points to.
    fn object(&mut self, out: &mut DwarfUnit, ty: &Type, name: &str) -> UnitEntryId {
        let entry = new(out, dw::DW_TAG_structure_type);
        set_name(out, entry, name);
        let (members, size) = match ty {
            Type::Str => (&STRING[..], ARRAY_SIZE),
            Type::Array(_) => (&ARRAY[..], ARRAY_SIZE),
            Type::Promise(value) => (&PROMISE[..], layout::BuiltInLayout::promise(self.module, value).size),
            Type::Struct(shape) => (&[][..], self.shapes[*shape as usize].size),
            _ => (&OBJECT[..], HEADER_SIZE),
        };
        set(out, entry, dw::DW_AT_byte_size, AttributeValue::Udata(size.into()));
        for part in members {
            self.plain_member(out, entry, *part);
        }
        match ty {
            Type::Struct(shape) => self.fields(out, entry, *shape),
            Type::Promise(value) => self.member(out, entry, "value", layout::PROMISE_VALUE, value),
            Type::Array(element) => {
                let pointer = new(out, dw::DW_TAG_pointer_type);
                set(out, pointer, dw::DW_AT_byte_size, AttributeValue::Udata(WORD.into()));
                if let Some(element) = self.of(out, element) {
                    set(out, pointer, dw::DW_AT_type, AttributeValue::UnitRef(element));
                }
                let member = member(out, entry, "elements", ELEMENTS);
                set(out, member, dw::DW_AT_type, AttributeValue::UnitRef(pointer));
            }
            _ => {}
        }
        entry
    }

    /// The fields of a shape, and for each optional one the bit that says it is present, called `name?`.
    fn fields(&mut self, out: &mut DwarfUnit, entry: UnitEntryId, shape: u32) {
        let module = self.module;
        let places: Vec<(u32, Option<(u32, u8)>)> =
            self.shapes[shape as usize].fields.iter().map(|field| (field.offset, field.presence)).collect();
        for (field, (offset, presence)) in module.shapes[shape as usize].fields.iter().zip(places) {
            self.member(out, entry, &field.name, offset, &field.ty);
            let Some((byte, mask)) = presence else { continue };
            let bit = out.unit.add(entry, dw::DW_TAG_member);
            set_name(out, bit, &format!("{}?", field.name));
            let at = u64::from(byte) * 8 + u64::from(mask.trailing_zeros());
            set(out, bit, dw::DW_AT_data_bit_offset, AttributeValue::Udata(at));
            set(out, bit, dw::DW_AT_bit_size, AttributeValue::Udata(1));
            set(out, bit, dw::DW_AT_artificial, AttributeValue::FlagPresent);
            if let Some(boolean) = self.of(out, &Type::I1) {
                set(out, bit, dw::DW_AT_type, AttributeValue::UnitRef(boolean));
            }
        }
    }

    fn member(&mut self, out: &mut DwarfUnit, parent: UnitEntryId, name: &str, offset: u32, ty: &Type) {
        let member = member(out, parent, name, offset);
        if let Some(ty) = self.of(out, ty) {
            set(out, member, dw::DW_AT_type, AttributeValue::UnitRef(ty));
        }
    }

    fn plain_member(&mut self, out: &mut DwarfUnit, parent: UnitEntryId, (name, offset, ty): (&str, u32, Plain)) {
        let ty = match ty {
            Plain::Object => self.of(out, &Type::Ptr),
            Plain::I64 => self.of(out, &Type::I64),
            Plain::U32 | Plain::Bytes => Some(self.plain(out, ty)),
        };
        let member = member(out, parent, name, offset);
        if let Some(ty) = ty {
            set(out, member, dw::DW_AT_type, AttributeValue::UnitRef(ty));
        }
    }

    /// The entry of `u32` or of the bytes of a string.
    fn plain(&mut self, out: &mut DwarfUnit, plain: Plain) -> UnitEntryId {
        if let Some(entry) = self.plain.get(&plain) {
            return *entry;
        }
        let entry = if plain == Plain::Bytes {
            let byte = base_type(out, "byte", dw::DW_ATE_UTF, 1);
            let bytes = new(out, dw::DW_TAG_array_type);
            set(out, bytes, dw::DW_AT_type, AttributeValue::UnitRef(byte));
            out.unit.add(bytes, dw::DW_TAG_subrange_type);
            bytes
        } else {
            base_type(out, "u32", dw::DW_ATE_unsigned, 4)
        };
        self.plain.insert(plain, entry);
        entry
    }
}

/// A new entry of the unit.
fn new(out: &mut DwarfUnit, tag: dw::DwTag) -> UnitEntryId {
    let root = out.unit.root();
    out.unit.add(root, tag)
}

fn set(out: &mut DwarfUnit, entry: UnitEntryId, name: dw::DwAt, value: AttributeValue) {
    out.unit.get_mut(entry).set(name, value);
}

fn set_name(out: &mut DwarfUnit, entry: UnitEntryId, name: &str) {
    let name = AttributeValue::StringRef(out.strings.add(name));
    set(out, entry, dw::DW_AT_name, name);
}

fn base_type(out: &mut DwarfUnit, name: &str, encoding: dw::DwAte, size: u32) -> UnitEntryId {
    let entry = new(out, dw::DW_TAG_base_type);
    set_name(out, entry, name);
    set(out, entry, dw::DW_AT_encoding, AttributeValue::Encoding(encoding));
    set(out, entry, dw::DW_AT_byte_size, AttributeValue::Udata(size.into()));
    entry
}

/// A member of `parent` without its type.
fn member(out: &mut DwarfUnit, parent: UnitEntryId, name: &str, offset: u32) -> UnitEntryId {
    let entry = out.unit.add(parent, dw::DW_TAG_member);
    set_name(out, entry, name);
    set(out, entry, dw::DW_AT_data_member_location, AttributeValue::Udata(offset.into()));
    entry
}

/// The member with the tag of a union and the names of its values.
fn tag(out: &mut DwarfUnit, entry: UnitEntryId, names: &[String]) {
    let ty = new(out, dw::DW_TAG_enumeration_type);
    set(out, ty, dw::DW_AT_byte_size, AttributeValue::Udata(1));
    for (value, name) in (0..).zip(names) {
        let one = out.unit.add(ty, dw::DW_TAG_enumerator);
        set_name(out, one, name);
        set(out, one, dw::DW_AT_const_value, AttributeValue::Udata(value));
    }
    let member = member(out, entry, "tag", 0);
    set(out, member, dw::DW_AT_type, AttributeValue::UnitRef(ty));
}
