//! The field order rule that the analysis and the runtime share (`contracts/layouts.md`): a header, a vtable pointer where
//! the class needs one, then, for each class from the root down, the presence bits of its optional fields and its fields
//! in declaration order with natural alignment. `ObjectLayout` of `rt-abi` places fields by the same rule.

use crate::repr::{Repr, WORD, align_up};

/// A field to lay out.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FieldSpec {
    /// Its name.
    pub name: String,
    /// How its value is held.
    pub repr: Repr,
    /// Whether it may be absent, and how the object says so.
    pub absence: Absence,
}

/// How an object says that a field is absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Absence {
    /// The field is always there.
    Never,
    /// An optional field of a pointer type without `undefined`: absent when it holds `undefined`.
    Undefined,
    /// Any other optional field: a presence bit.
    Bit,
    /// A field that the program may read before it has a value: the same bit, and a read without it throws.
    Unset,
}

impl Absence {
    /// Whether the field has a presence bit.
    #[must_use]
    pub fn has_bit(self) -> bool {
        matches!(self, Absence::Bit | Absence::Unset)
    }
}

/// Where an optional field says whether it is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Presence {
    /// The offset of the byte in the object.
    pub offset: u32,
    /// The bit of the byte.
    pub bit: u8,
}

/// A field with its place.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Field {
    /// Its name.
    pub name: String,
    /// How its value is held.
    pub repr: Repr,
    /// Its offset from the start of the object.
    pub offset: u32,
    /// Whether it may be absent.
    pub absence: Absence,
    /// Its presence bit, if it has one.
    pub presence: Option<Presence>,
}

/// The layout of an object.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Layout {
    /// The end of the last field, where more fields go on.
    end: u32,
    /// Whether a vtable pointer follows the header.
    pub vtable: bool,
    /// The fields, in the order of the object.
    pub fields: Vec<Field>,
    /// The size, header included, a multiple of the alignment.
    pub size: u32,
    /// The alignment: 8, or 16 with a `decimal`.
    pub align: u32,
    /// The bytes of the presence bitmaps.
    pub presence_bytes: u32,
}

impl Layout {
    /// The layout of an object whose fields come in `levels`: one for an object type, one per class from the root
    /// down for a class.
    #[must_use]
    pub fn new(levels: &[Vec<FieldSpec>], vtable: bool) -> Self {
        let end = if vtable { 2 * WORD } else { WORD };
        let mut layout = Layout { end, vtable, fields: Vec::new(), size: end, align: WORD, presence_bytes: 0 };
        for level in levels {
            layout.extend(level);
        }
        layout
    }

    /// Adds the fields of one more class of the chain after the last one.
    pub fn extend(&mut self, level: &[FieldSpec]) {
        let bits_at = self.end;
        let mut bits = 0;
        let bytes = count_bits(level).div_ceil(u8::BITS);
        self.end += bytes;
        self.presence_bytes += bytes;
        for field in level {
            let presence = field.absence.has_bit().then(|| {
                let bit = u8::try_from(bits % u8::BITS).unwrap_or_default();
                let place = Presence { offset: bits_at + bits / u8::BITS, bit };
                bits += 1;
                place
            });
            let (size, align) = field.repr.layout();
            let offset = align_up(self.end, align);
            self.end = offset + size;
            self.align = self.align.max(align);
            let (name, repr, absence) = (field.name.clone(), field.repr.clone(), field.absence);
            self.fields.push(Field { name, repr, offset, absence, presence });
        }
        self.size = align_up(self.end, self.align);
    }

    /// The field `name`.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }
}

/// The fields of a level that have a presence bit.
fn count_bits(level: &[FieldSpec]) -> u32 {
    level.iter().map(|f| u32::from(f.absence.has_bit())).sum()
}
