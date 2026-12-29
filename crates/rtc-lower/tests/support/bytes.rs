//! The numbers at any place of an array of bytes, for the interpreter.

use rtc_ir::{Type, Value};

use super::{Data, Frame, Items, wrapped};

/// The low byte of `value`.
fn low_byte(value: i64) -> u8 {
    value.to_le_bytes()[0]
}

impl Frame<'_, '_> {
    fn width(ty: &Type) -> usize {
        match ty {
            Type::F64 => 8,
            Type::F32 => 4,
            ty => ty.int_bits().expect("a number") as usize / 8,
        }
    }

    /// The array `array` and the place `at` in it.
    fn byte_place(&self, array: Value, at: Value) -> (Items, usize) {
        let Data::Array(items) = self.get(array) else { panic!("{array} is not an array") };
        (items, usize::try_from(self.int(at)).expect("a place"))
    }

    pub(super) fn load_bytes(&self, ty: &Type, big: bool, (array, at): (Value, Value)) -> Data {
        let (items, at) = self.byte_place(array, at);
        let mut bytes: Vec<u8> = items.borrow()[at..at + Self::width(ty)]
            .iter()
            .map(|item| match item {
                Data::Int(value) => low_byte(*value),
                other => panic!("{other:?} is not a byte"),
            })
            .collect();
        if !big {
            bytes.reverse();
        }
        let bits = bytes.iter().fold(0, |bits: u64, byte| bits << 8 | u64::from(*byte));
        match ty {
            Type::F64 => Data::Float(f64::from_bits(bits)),
            Type::F32 => Data::Float(f64::from(f32::from_bits(u32::try_from(bits).expect("32 bits")))),
            ty => Data::Int(wrapped(i128::from(bits), ty.int_bits().expect("an integer"))),
        }
    }

    pub(super) fn store_bytes(&self, big: bool, (array, at): (Value, Value), value: Value) -> Data {
        let (items, at) = self.byte_place(array, at);
        let ty = self.ty(value);
        let bits = match ty {
            Type::F64 => self.float(value).to_bits(),
            Type::F32 => {
                let single: f32 = self.float(value).to_string().parse().expect("a number");
                u64::from(single.to_bits())
            }
            _ => self.int(value).cast_unsigned(),
        };
        let mut bytes = bits.to_le_bytes()[..Self::width(ty)].to_vec();
        if big {
            bytes.reverse();
        }
        for (item, byte) in items.borrow_mut()[at..].iter_mut().zip(bytes) {
            *item = Data::Int(wrapped(i128::from(byte), 8));
        }
        Data::Unit
    }
}
