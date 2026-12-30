//! The rows of `contracts/layouts.md`. Each test writes the bytes a compiled program writes, at the offsets of the
//! contract, and reads them through the types of the runtime, or the other way round (010 FR-002 to FR-005, FR-007 to
//! FR-009, FR-013). `crates/rtc-codegen-harness/tests/layouts` does
//! the same from generated programs.

use std::mem::offset_of;

use rt_abi::array::{Array, ELEMENTS_OFFSET, Elements, buffer_size, grown_capacity};
use rt_abi::decimal::Decimal;
use rt_abi::header::{Header, Region};
use rt_abi::layouts::{
    Closure, Field, Layout, Nullable, ObjectLayout, Optional, Union, Vtable, is_object, nullable_pointer, undefined,
};
use rt_abi::object::kind;
use rt_abi::promise::{Continuation, Promise, PromiseState, VALUE_OFFSET, Waiting};

fn size(size: u32, align: u32) -> Layout {
    Layout { size, align }
}

fn offsets(layout: &ObjectLayout) -> Vec<u32> {
    layout.fields.iter().map(|f| f.offset).collect()
}

fn fields(layouts: &[Layout]) -> Vec<Field> {
    layouts.iter().copied().map(Field::new).collect()
}

/// `N` bytes at a multiple of 16, as every object is.
#[repr(align(16))]
struct Memory<const N: usize>([u8; N]);

impl<const N: usize> Memory<N> {
    fn new() -> Self {
        Self([0; N])
    }

    fn put(&mut self, at: usize, bytes: &[u8]) {
        self.0[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn word(&self, at: usize) -> u64 {
        u64::from_le_bytes(self.0[at..at + 8].try_into().expect("8 bytes"))
    }

    fn read<T: Copy>(&self) -> T {
        assert!(size_of::<T>() <= N && align_of::<T>() <= 16);
        // SAFETY: the memory is initialized, aligned and large enough, and each test reads the type it wrote.
        unsafe { std::ptr::from_ref(self).cast::<T>().read() }
    }

    fn write<T: Copy>(&mut self, value: T) {
        assert!(size_of::<T>() <= N && align_of::<T>() <= 16);
        // SAFETY: the memory is aligned and large enough, and borrowed for writing.
        unsafe { std::ptr::from_mut(self).cast::<T>().write(value) }
    }
}

#[test]
fn scalars_have_their_native_size() {
    assert_eq!([Layout::BYTE, Layout::WORD, Layout::DOUBLE], [size(1, 1), size(4, 4), size(8, 8)]);
    assert_eq!([Layout::CLOSURE, Layout::DECIMAL], [size(16, 8), size(16, 16)]);
}

#[test]
fn the_struct_of_story_1() {
    // { id: i64; name: string; active: boolean }
    let layout = ObjectLayout::new(false).with_fields(&fields(&[Layout::DOUBLE, Layout::DOUBLE, Layout::BYTE]));
    assert_eq!(offsets(&layout), [8, 16, 24]);
    assert_eq!(layout.layout(), size(32, 8));
}

#[test]
fn fields_keep_their_declaration_order_and_are_padded() {
    let declared = [Layout::BYTE, Layout::DOUBLE, Layout::BYTE, Layout::WORD, Layout::DECIMAL, Layout::BYTE];
    let layout = ObjectLayout::new(false).with_fields(&fields(&declared));
    assert_eq!(offsets(&layout), [8, 16, 24, 28, 32, 48]);
    assert_eq!(layout.layout(), size(64, 16));
    assert_eq!(ObjectLayout::new(false).layout(), size(8, 8), "an empty object type is its header");
}

#[test]
fn a_subclass_goes_on_where_its_superclass_ends() {
    let base = ObjectLayout::new(true).with_fields(&fields(&[Layout::DOUBLE, Layout::BYTE]));
    let derived = base.with_fields(&fields(&[Layout::BYTE, Layout::WORD]));
    assert_eq!((offsets(&base), base.layout()), (vec![16, 24], size(32, 8)));
    assert_eq!((offsets(&derived), derived.layout()), (vec![16, 24, 25, 28], size(32, 8)));
    assert_eq!(derived.fields[..2], base.fields[..], "a field keeps its offset in the subclasses");
}

#[test]
fn presence_bits_come_before_the_fields_of_their_class() {
    let optional = Field::with_presence_bit(Layout::WORD);
    let base = ObjectLayout::new(false).with_fields(&[optional, Field::new(Layout::BYTE), optional]);
    assert_eq!(offsets(&base), [12, 16, 20]);
    assert_eq!(base.fields.iter().map(|f| f.presence).collect::<Vec<_>>(), [Some((8, 1)), None, Some((8, 2))]);
    let derived = base.with_fields(&[Field::with_presence_bit(Layout::BYTE); 9]);
    assert_eq!(derived.fields[3].presence, Some((24, 1)));
    assert_eq!(derived.fields[10].presence, Some((24, 128)));
    assert_eq!(derived.fields[11].presence, Some((25, 1)), "the ninth bit is in the next byte");
    assert_eq!(derived.fields[3].offset, 26);
    assert_eq!(derived.layout(), size(40, 8));
}

#[test]
fn null_and_undefined_are_addresses_no_object_has() {
    let mut object = 0_u64;
    let pointer = (&raw mut object).cast::<u8>();
    assert_eq!(nullable_pointer(std::ptr::null_mut()), Nullable::Null);
    assert_eq!(nullable_pointer(undefined()), Nullable::Undefined);
    assert_eq!(nullable_pointer(pointer), Nullable::Value(pointer));
    assert_eq!([0, 8, 9, 16].map(is_object), [false, false, false, true]);
    assert_eq!(size_of::<*mut u8>(), 8);
}

#[test]
fn small_optionals_are_a_tag_and_a_value() {
    assert_eq!(
        [Layout::BYTE, Layout::WORD, Layout::DOUBLE].map(Layout::optional),
        [size(2, 1), size(8, 4), size(16, 8)]
    );
    assert_eq!(Layout::DECIMAL.optional(), size(32, 16));
    let sizes = [size_of::<Optional<u8>>(), size_of::<Optional<i32>>(), size_of::<Optional<f64>>()];
    assert_eq!(sizes, [2, 8, 16]);

    let mut memory = Memory::<16>::new();
    memory.put(8, &(-7_i64).to_le_bytes());
    assert_eq!(memory.read::<Optional<i64>>().get(), Nullable::Value(-7));
    memory.put(0, &[1]);
    assert_eq!(memory.read::<Optional<i64>>().get(), Nullable::Null);
    memory.put(0, &[2]);
    assert_eq!(memory.read::<Optional<i64>>().get(), Nullable::Undefined);
    for value in [Nullable::Value(3_i32), Nullable::Null, Nullable::Undefined] {
        assert_eq!(Optional::from(value).get(), value);
    }
}

#[test]
fn general_unions_have_their_payload_at_byte_8() {
    let string_or_int = Layout::union(&[Layout::DOUBLE, Layout::WORD]);
    assert_eq!(string_or_int, size(16, 8));
    assert_eq!(Layout::union(&[Layout::BYTE, Layout::WORD]), size(16, 8));
    assert_eq!(Layout::union(&[Layout::DECIMAL, Layout::BYTE]), size(24, 8));
    let large = Layout::DECIMAL.optional();
    assert!(large.is_boxed_in_union() && !Layout::DECIMAL.is_boxed_in_union());
    assert_eq!(Layout::union(&[large, Layout::BYTE]), size(16, 8), "a boxed member is a pointer");
    assert_eq!((size_of::<Union<1>>(), size_of::<Union<2>>(), align_of::<Union<2>>()), (16, 24, 8));

    let mut memory = Memory::<32>::new();
    memory.put(0, &[1]);
    memory.put(8, &(-5_i32).to_le_bytes());
    let union: Union<1> = memory.read();
    assert_eq!(union.tag(), 1);
    // SAFETY: an `i32` was written as the payload.
    assert_eq!(unsafe { union.payload::<i32>() }, -5);

    let price = Decimal::new(true, 1999, 2).expect("a decimal");
    memory.write(Union::<2>::new(3, price));
    assert_eq!((memory.0[0], memory.word(8), memory.word(16)), (3, 1999, 1 << 32 | 2 << 33));
    // SAFETY: a `Decimal` was written as the payload.
    assert_eq!(unsafe { memory.read::<Union<2>>().payload::<Decimal>() }, price);
}

#[test]
fn arrays_are_a_header_object_and_a_buffer() {
    let at = [offset_of!(Array, header), offset_of!(Array, length), offset_of!(Array, capacity)];
    assert_eq!((at, offset_of!(Array, elements)), ([0, 8, 16], 24));
    assert_eq!((size_of::<Array>(), align_of::<Array>()), (32, 8));
    let at = [offset_of!(Elements, header), offset_of!(Elements, elem_type), offset_of!(Elements, elem_size)];
    assert_eq!((at, ELEMENTS_OFFSET), ([0, 8, 12], 16));

    let mut buffer = Memory::<32>::new();
    buffer.write(Elements { header: Header::new(kind::ELEMENTS, Region::Heap), elem_type: kind::RAW, elem_size: 1 });
    let mut array = Array {
        header: Header::new(kind::ARRAY, Region::Heap),
        length: 0,
        capacity: 16,
        elements: (&raw mut buffer.0).cast::<u8>().wrapping_add(ELEMENTS_OFFSET),
    };
    let start = array.buffer().expect("a buffer");
    // SAFETY: `start` is the buffer written above.
    assert_eq!(unsafe { ((*start.as_ptr()).elem_type, (*start.as_ptr()).elem_size) }, (kind::RAW, 1));
    array.elements = std::ptr::null_mut();
    assert_eq!(array.buffer(), None);
}

#[test]
fn growth_doubles_the_capacity() {
    assert_eq!([(0, 1), (4, 5), (8, 9), (8, 100)].map(|(c, n)| grown_capacity(c, n)), [4, 8, 16, 100]);
    assert_eq!(grown_capacity(i64::MAX - 1, i64::MAX), i64::MAX);
    assert_eq!(buffer_size(0, 8), Some(16));
    assert_eq!(buffer_size(10, 24), Some(256));
    assert_eq!(buffer_size(3, 0), Some(16));
    for (capacity, elem_size) in [(-1, 8), (i64::MAX, 8), (i64::MAX / 8, 8), (1 << 62, 1), (i64::MAX, 1)] {
        assert_eq!(buffer_size(capacity, elem_size), None, "{capacity} of {elem_size}");
    }
}

#[test]
fn closures_are_code_and_environment() {
    assert_eq!((offset_of!(Closure, code), offset_of!(Closure, env), size_of::<Closure>()), (0, 8, 16));
    let mut env = 0_u64;
    let closure = Closure { code: std::ptr::without_provenance(64), env: (&raw mut env).cast() };
    let mut memory = Memory::<16>::new();
    memory.write(closure);
    assert_eq!((memory.word(0), memory.word(8)), (64, (&raw const env).addr() as u64));
    assert_eq!(memory.read::<Closure>(), closure);
}

/// A vtable with its slots, as the compiler writes it in read-only memory.
#[repr(C)]
struct WholeVtable {
    start: Vtable,
    slots: [*const (); 2],
}

#[test]
fn vtables_hold_the_class_the_superclass_and_the_slots() {
    let slots = [std::ptr::without_provenance(32), std::ptr::without_provenance(48)];
    let animal = WholeVtable { start: Vtable { class_id: 300, superclass: std::ptr::null() }, slots };
    let animal_vtable = (&raw const animal).cast::<Vtable>();
    let dog = WholeVtable { start: Vtable { class_id: 301, superclass: animal_vtable }, slots };
    let dog_vtable = (&raw const dog).cast::<Vtable>();
    assert_eq!((offset_of!(WholeVtable, slots), offset_of!(Vtable, superclass)), (16, 8));
    // SAFETY: both are whole vtables with two slots and a chain that ends in null.
    unsafe {
        assert_eq!([0, 1].map(|i| Vtable::slot(dog_vtable, i)), slots);
        assert!(Vtable::inherits(dog_vtable, 301) && Vtable::inherits(dog_vtable, 300));
        assert!(Vtable::inherits(animal_vtable, 300) && !Vtable::inherits(animal_vtable, 301));
        assert!(!Vtable::inherits(std::ptr::null(), 300));
    }
}

#[test]
fn promises_store_their_value_unboxed() {
    let at = [offset_of!(Promise, state), offset_of!(Promise, flags), offset_of!(Promise, continuations)];
    assert_eq!((at, offset_of!(Promise, reason), VALUE_OFFSET), ([8, 12, 16], 24, 32));
    let states = [PromiseState::Pending, PromiseState::Fulfilled, PromiseState::Rejected];
    assert_eq!(states.map(|s| s as u32), [0, 1, 2]);
    let at = [offset_of!(Continuation, resume), offset_of!(Continuation, state), offset_of!(Continuation, previous)];
    let of_arena =
        [offset_of!(Continuation, arena), offset_of!(Continuation, arena_state), offset_of!(Continuation, owner)];
    assert_eq!((offset_of!(Continuation, context), offset_of!(Continuation, place)), (56, 64));
    assert_eq!((offset_of!(Waiting, point), offset_of!(Waiting, promise)), (8, 16));
    assert_eq!((at, of_arena, size_of::<Continuation>()), ([8, 16, 24], [32, 40, 48], 72));
}

#[test]
fn decimals_are_coefficient_sign_and_scale() {
    let price = Decimal::new(true, 1999, 2).expect("a decimal");
    assert_eq!(price.to_bits(), 0x7CF | 1 << 96 | 2 << 97);
    assert_eq!((price.coefficient(), price.scale(), price.is_negative()), (1999, 2, true));
    assert_eq!(Decimal::from_bits(price.to_bits()), Some(price));
    let largest = Decimal::new(false, 10_u128.pow(28) - 1, 28).expect("28 digits");
    assert_eq!((largest.coefficient(), largest.scale()), (10_u128.pow(28) - 1, 28));
    assert_eq!(Decimal::new(true, 0, 3), Decimal::new(false, 0, 3), "zero has no sign");
    assert_eq!(Decimal::new(false, 10_u128.pow(28), 0), None);
    assert_eq!(Decimal::new(false, 1, 29), None);
    let wrong = [10_u128.pow(28), 1 << 96, 29 << 97, 1 << 102, 1 << 127];
    assert_eq!(wrong.map(Decimal::from_bits), [None; 5], "too many digits, −0, a scale of 29, bits past the scale");
    assert_eq!((size_of::<Decimal>(), align_of::<Decimal>()), (16, 16));
}
