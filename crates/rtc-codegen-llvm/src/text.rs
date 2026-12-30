//! The pieces of the text of LLVM IR: types, values, names and data.

use std::fmt::{self, Write as _};
use std::rc::Rc;

use rtc_codegen_common::layout::Scalar;
use rtc_codegen_common::program::Address;

/// A type of LLVM that a scalar has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ty {
    /// The result of a comparison, which no value of the program has.
    I1,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    /// An address, which the instructions on memory take. A value of the program holds it as an `I64`.
    Ptr,
}

impl Ty {
    pub fn of(scalar: Scalar) -> Self {
        match scalar {
            Scalar::I8 => Self::I8,
            Scalar::I16 => Self::I16,
            Scalar::I32 => Self::I32,
            Scalar::I64 => Self::I64,
            Scalar::F32 => Self::F32,
            Scalar::F64 => Self::F64,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::I1 => "i1",
            Self::I8 => "i8",
            Self::I16 => "i16",
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::F32 => "float",
            Self::F64 => "double",
            Self::Ptr => "ptr",
        }
    }

    pub const fn bits(self) -> u32 {
        match self {
            Self::I1 => 1,
            Self::I8 => 8,
            Self::I16 => 16,
            Self::I32 | Self::F32 => 32,
            Self::I64 | Self::F64 | Self::Ptr => 64,
        }
    }

    pub const fn is_float(self) -> bool {
        matches!(self, Self::F32 | Self::F64)
    }

    /// The integer of the same bits.
    pub const fn as_int(self) -> Self {
        match self {
            Self::F32 => Self::I32,
            Self::F64 | Self::Ptr => Self::I64,
            other => other,
        }
    }

    /// The type of a parameter; the caller extends the small ones with zeros.
    pub const fn param(self) -> &'static str {
        match self {
            Self::I8 => "i8 zeroext",
            Self::I16 => "i16 zeroext",
            other => other.name(),
        }
    }

    pub const fn zero(self) -> &'static str {
        match self {
            Self::F32 | Self::F64 => "0.0",
            Self::Ptr => "null",
            _ => "0",
        }
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A value: a constant, or the name of what an instruction gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Val {
    text: Rc<str>,
    pub ty: Ty,
}

impl Val {
    pub fn new(ty: Ty, text: impl Into<Rc<str>>) -> Self {
        Self { text: text.into(), ty }
    }

    /// The integer whose low bits are those of `value`.
    pub fn int(ty: Ty, value: i64) -> Self {
        let kept = 64 - ty.bits();
        Self::new(ty, (value << kept >> kept).to_string())
    }

    pub fn zero(ty: Ty) -> Self {
        Self::new(ty, ty.zero())
    }

    /// The value without its type.
    pub fn bare(&self) -> &str {
        &self.text
    }
}

/// The value after its type, as most instructions take their first operand.
impl fmt::Display for Val {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.ty, self.text)
    }
}

/// Writes `bytes` between quotes, those that are no plain character as two digits.
fn quoted(out: &mut String, bytes: &[u8]) {
    out.push('"');
    for byte in bytes {
        if matches!(byte, b' '..=b'~') && !matches!(byte, b'"' | b'\\') {
            out.push(char::from(*byte));
        } else {
            let _ = write!(out, "\\{byte:02X}");
        }
    }
    out.push('"');
}

/// The name of a function or of a variable.
pub(crate) fn global(name: &str) -> String {
    let mut out = String::from("@");
    quoted(&mut out, name.as_bytes());
    out
}

/// The type and the contents of `bytes`, with the addresses in the places of `addresses`.
pub(crate) fn data(bytes: &[u8], mut addresses: Vec<Address>) -> String {
    const WORD: usize = 8;
    addresses.sort_by_key(|address| address.at);
    let mut parts: Vec<(String, String)> = Vec::new();
    let plain = |parts: &mut Vec<(String, String)>, bytes: &[u8]| {
        if !bytes.is_empty() {
            let mut text = String::from("c");
            quoted(&mut text, bytes);
            parts.push((format!("[{} x i8]", bytes.len()), text));
        }
    };
    let mut start = 0;
    for address in &addresses {
        let at = address.at as usize;
        plain(&mut parts, &bytes[start..at]);
        let symbol = global(&address.symbol);
        let value = if address.offset == 0 {
            symbol
        } else {
            format!("getelementptr (i8, ptr {symbol}, i64 {})", address.offset)
        };
        parts.push(("ptr".to_owned(), value));
        start = at + WORD;
    }
    plain(&mut parts, &bytes[start..]);
    if parts.is_empty() {
        return "[0 x i8] zeroinitializer".to_owned();
    }
    let types: Vec<&str> = parts.iter().map(|(ty, _)| ty.as_str()).collect();
    let values: Vec<String> = parts.iter().map(|(ty, value)| format!("{ty} {value}")).collect();
    format!("<{{ {} }}> <{{ {} }}>", types.join(", "), values.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_has_the_low_bits_of_its_type() {
        assert_eq!(Val::int(Ty::I8, 255).to_string(), "i8 -1");
        assert_eq!(Val::int(Ty::I64, i64::MIN).bare(), "-9223372036854775808");
        assert_eq!(Val::int(Ty::I32, 1 << 40).bare(), "0");
        assert_eq!(Val::zero(Ty::F64).to_string(), "double 0.0");
    }

    #[test]
    fn a_name_has_no_character_that_ends_it() {
        assert_eq!(global("src/a \"b\\é"), "@\"src/a \\22b\\5C\\C3\\A9\"");
    }

    #[test]
    fn data_has_its_addresses_among_its_bytes() {
        let address = |at, offset| Address { at, symbol: "x".to_owned(), offset, is_function: false };
        let text = data(b"ab\0\0\0\0\0\0\0\0c", vec![address(2, 16)]);
        assert_eq!(
            text,
            "<{ [2 x i8], ptr, [1 x i8] }> <{ [2 x i8] c\"ab\", ptr getelementptr (i8, ptr @\"x\", i64 16), \
             [1 x i8] c\"c\" }>"
        );
        assert_eq!(data(&[0; 8], vec![address(0, 0)]), "<{ ptr }> <{ ptr @\"x\" }>");
        assert_eq!(data(b"", Vec::new()), "[0 x i8] zeroinitializer");
    }
}
