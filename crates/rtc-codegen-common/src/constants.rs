//! The objects of a constant laid out in read-only memory (015 FR-006): one block of bytes for all of them, with the
//! places where the program object writes what is known only when the modules join.

use std::collections::HashMap;

use rt_abi::header::Header;
use rt_abi::image::BigIntImage;
use rt_abi::object::{UNDEFINED, kind};
use rtc_analysis::repr::Repr;
use rtc_ir::{Constant, ConstantObject, Item, Module, Type};

use crate::data;
use crate::layout::{
    ARRAY_OF_STRINGS, BuiltInLayout, PAYLOAD_OFFSET, Part, Scalar, ShapeLayout, ValueLayout, WORD, optional_tag, repr,
};

/// The offsets of the fields of an array, and the bytes of its buffer before the first element.
const LENGTH: usize = 8;
const CAPACITY: usize = 16;
const ELEMENTS: usize = 24;
const BUFFER_HEAD: usize = 16;
/// The offset of the vtable in an object.
const VTABLE: usize = 8;

/// The objects of a constant.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConstantEntry {
    /// Its symbol, at the first object.
    pub name: String,
    /// The objects one after another, without what the other fields say.
    pub bytes: Vec<u8>,
    /// The offset of each header that has no type id yet, and the key of its type.
    pub types: Vec<(u32, String)>,
    /// The offset of each pointer to a vtable, and the key of the class.
    pub vtables: Vec<(u32, String)>,
    /// The offset of each pointer to another object of the constant, and the offset of that object.
    pub addresses: Vec<(u32, u32)>,
}

/// The symbol of the constant `id` of the module `module`.
#[must_use]
pub fn constant_symbol(module: &str, id: u32) -> String {
    format!("rt.constant.{module}.{id}")
}

/// A scalar of a value.
#[derive(Clone, Copy)]
enum Word {
    Bits(u64),
    /// The object at this offset of the constant.
    Address(u32),
}

/// The constant on its way to bytes.
struct Image<'m> {
    module: &'m Module,
    entry: ConstantEntry,
    /// Where each object starts.
    starts: Vec<u32>,
    /// Where each string and each large `bigint` starts, by its bytes.
    texts: HashMap<Vec<u8>, u32>,
    /// Where each other object starts, and its bytes.
    written: Vec<(u32, u32)>,
}

impl ConstantEntry {
    /// The bytes of `constant`, the one of number `id` of `module`.
    ///
    /// # Errors
    ///
    /// When it is larger than 4 GiB, or has a value that no constant can hold.
    pub fn new(module: &Module, id: u32, constant: &Constant) -> Result<Self, String> {
        Image::new(module, id, constant).map(|image| image.entry)
    }
}

/// The map that `rt_constant_copy` takes to make the objects of `constant` again (010 `contracts/api-rt-abi.md`), without
/// its strings and large `bigint`s.
///
/// # Errors
///
/// As [`ConstantEntry::new`].
pub fn copy_map(module: &Module, id: u32, constant: &Constant) -> Result<Vec<u32>, String> {
    let image = Image::new(module, id, constant)?;
    let count = small(image.written.len())?;
    // The object that has the byte `at`, by its number, and how far from its start the byte is.
    let holder = |at: u32| {
        let next = image.written.partition_point(|(start, _)| *start <= at);
        let (start, size) = *image.written.get(next.checked_sub(1)?)?;
        (at < start + size).then(|| [small(next - 1).unwrap_or(u32::MAX), at - start])
    };
    let mut map = vec![count];
    map.extend(image.written.iter().flat_map(|(start, size)| [*start, *size]));
    let pointers = image.entry.addresses.iter().filter_map(|(at, target)| Some([holder(*at)?, holder(*target)?]));
    map.extend(pointers.flatten().flatten());
    Ok(map)
}

impl<'m> Image<'m> {
    fn new(module: &'m Module, id: u32, constant: &Constant) -> Result<Self, String> {
        let entry = ConstantEntry { name: constant_symbol(&module.name, id), ..ConstantEntry::default() };
        let mut image = Self { module, entry, starts: Vec::new(), texts: HashMap::new(), written: Vec::new() };
        for object in &constant.objects {
            let start = image.reserve_written(size_of_object(module, &object.ty)?)?;
            image.starts.push(start);
        }
        for (at, object) in constant.objects.iter().enumerate() {
            image.object(image.starts[at], object)?;
        }
        Ok(image)
    }
}

/// The bytes of an object without its elements.
fn size_of_object(module: &Module, ty: &Type) -> Result<usize, String> {
    match ty {
        Type::Struct(shape) => Ok(ShapeLayout::of(module, *shape).size as usize),
        Type::Array(_) => Ok(ELEMENTS + size_of::<u64>()),
        ty => Err(format!("a constant object of type {ty}")),
    }
}

fn small(offset: usize) -> Result<u32, String> {
    u32::try_from(offset).map_err(|_| "a constant of more than 4 GiB".to_owned())
}

/// The bytes that a scalar takes.
const fn width(scalar: Scalar) -> usize {
    match scalar {
        Scalar::I8 => 1,
        Scalar::I16 => 2,
        Scalar::I32 | Scalar::F32 => 4,
        Scalar::I64 | Scalar::F64 => 8,
    }
}

impl Image<'_> {
    /// Zeros for an object of `size` bytes, and where they start.
    fn reserve(&mut self, size: usize) -> Result<u32, String> {
        let start = self.entry.bytes.len().next_multiple_of(rt_abi::object::OBJECT_ALIGN);
        self.entry.bytes.resize(start + size, 0);
        small(start)
    }

    /// The same for an object that a program may write.
    fn reserve_written(&mut self, size: usize) -> Result<u32, String> {
        let start = self.reserve(size)?;
        self.written.push((start, small(size)?));
        Ok(start)
    }

    /// An object that is whole as it is, one for all that are equal.
    fn whole(&mut self, object: Vec<u8>) -> Result<Word, String> {
        if let Some(start) = self.texts.get(&object) {
            return Ok(Word::Address(*start));
        }
        let start = self.reserve(object.len())?;
        self.write(start as usize, &object);
        self.texts.insert(object, start);
        Ok(Word::Address(start))
    }

    fn write(&mut self, at: usize, bytes: &[u8]) {
        self.entry.bytes[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn write_word(&mut self, at: usize, word: Word, width: usize) -> Result<(), String> {
        match word {
            Word::Bits(bits) => self.write(at, &bits.to_le_bytes()[..width]),
            Word::Address(target) => self.entry.addresses.push((small(at)?, target)),
        }
        Ok(())
    }

    /// The header of an object whose type the program numbers.
    fn header(&mut self, start: u32, key: String) {
        self.write(start as usize, &Header::immortal(0).bits().to_le_bytes());
        self.entry.types.push((start, key));
    }

    fn object(&mut self, start: u32, object: &ConstantObject) -> Result<(), String> {
        match &object.ty {
            Type::Array(element) => self.array(start, element, &object.items),
            Type::Struct(shape) => self.shaped(start, *shape, &object.items),
            ty => Err(format!("a constant object of type {ty}")),
        }
    }

    fn shaped(&mut self, start: u32, shape: u32, items: &[Item]) -> Result<(), String> {
        let layout = ShapeLayout::of(self.module, shape);
        let shape = &self.module.shapes[shape as usize];
        if shape.vtable.is_some() {
            self.entry.vtables.push((small(start as usize + VTABLE)?, layout.key.clone()));
        }
        self.header(start, layout.key);
        for ((field, place), item) in shape.fields.iter().zip(&layout.fields).zip(items) {
            if *item == Item::Absent {
                continue;
            }
            if let Some((byte, bit)) = place.presence {
                self.entry.bytes[(start + byte) as usize] |= bit;
            }
            self.value((start + place.offset) as usize, &place.value, &field.ty, item)?;
        }
        Ok(())
    }

    fn array(&mut self, start: u32, element: &Type, items: &[Item]) -> Result<(), String> {
        match BuiltInLayout::array(self.module, element) {
            Some(layout) => self.header(start, layout.key),
            None => self.write(start as usize, &Header::immortal(ARRAY_OF_STRINGS).bits().to_le_bytes()),
        }
        if items.is_empty() {
            return Ok(());
        }
        let layout = ValueLayout::of(self.module, element);
        let size = layout.size as usize;
        let buffer = self.reserve_written(BUFFER_HEAD + items.len() * size)? as usize;
        self.write(buffer, &Header::immortal(kind::ELEMENTS).bits().to_le_bytes());
        self.write(buffer + 8, &layout.element_kind().to_le_bytes());
        self.write(buffer + 12, &layout.size.to_le_bytes());
        let start = start as usize;
        for at in [LENGTH, CAPACITY] {
            self.write(start + at, &(items.len() as u64).to_le_bytes());
        }
        let first = buffer + BUFFER_HEAD;
        self.write_word(start + ELEMENTS, Word::Address(small(first)?), size_of::<u64>())?;
        for (at, item) in items.iter().enumerate() {
            self.value(first + at * size, &layout, element, item)?;
        }
        Ok(())
    }

    /// Writes `item`, a value of type `ty` held as `layout`, at `at`.
    fn value(&mut self, at: usize, layout: &ValueLayout, ty: &Type, item: &Item) -> Result<(), String> {
        if let (Item::Decimal(bits), [low, high]) = (item, layout.parts.as_slice()) {
            for (part, bits) in [(low, bits & u128::from(u64::MAX)), (high, bits >> u64::BITS)] {
                self.write(at + part.offset as usize, &u64::try_from(bits).unwrap_or(0).to_le_bytes());
            }
            return Ok(());
        }
        let (Item::Member(member, value), Type::Union(union)) = (item, ty) else {
            let word = self.scalar(item)?;
            let part = layout.parts.first().ok_or_else(|| format!("a constant of type {ty}"))?;
            return self.write_word(at, word, width(part.scalar));
        };
        let member = &self.module.unions[*union as usize][*member as usize];
        let held = ValueLayout::of(self.module, member);
        let is_unit = matches!(**value, Item::Null | Item::Undefined);
        match &layout.repr {
            Some(Repr::Optional(_)) => {
                self.write(at, &[optional_tag(member)]);
                if is_unit { Ok(()) } else { self.value(at + layout.parts[1].offset as usize, &held, member, value) }
            }
            Some(Repr::Union(reprs)) => {
                let tag =
                    position(self.module, reprs, member).ok_or_else(|| format!("the union does not hold {member}"))?;
                self.write(at, &[tag]);
                let word = self.scalar(value)?;
                // A scalar takes a whole word of the payload, with zeros above it.
                let word = match (word, held.parts.first()) {
                    (Word::Bits(bits), Some(Part { scalar, .. })) => {
                        Word::Bits(bits & (u64::MAX >> (64 - 8 * width(*scalar))))
                    }
                    (word, _) => word,
                };
                self.write_word(at + PAYLOAD_OFFSET as usize, word, WORD as usize)
            }
            _ => self.value(at, layout, member, value),
        }
    }

    /// The scalar of a value that is not of a union.
    fn scalar(&mut self, item: &Item) -> Result<Word, String> {
        Ok(match item {
            Item::Null => Word::Bits(rt_abi::object::NULL as u64),
            Item::Undefined => Word::Bits(UNDEFINED as u64),
            Item::Int(value) => Word::Bits(value.cast_unsigned()),
            Item::F32(bits) => Word::Bits(u64::from(*bits)),
            Item::F64(bits) => Word::Bits(*bits),
            Item::Str(text) => self.whole(data::string(text)?)?,
            Item::BigInt(digits) => match data::bigint(digits)? {
                BigIntImage::Inline(word) => Word::Bits(word),
                BigIntImage::Limbs(object) => self.whole(object)?,
            },
            Item::Object(id) => Word::Address(self.starts[*id as usize]),
            Item::Absent | Item::Decimal(_) | Item::Member(..) => {
                return Err("a value of a constant out of its place".to_owned());
            }
        })
    }
}

/// The place of the way `member` is held among those of a general union.
fn position(module: &Module, reprs: &[Repr], member: &Type) -> Option<u8> {
    let held = repr(module, member)?;
    (0..).zip(reprs).find(|(_, repr)| **repr == held).map(|(at, _)| at)
}
