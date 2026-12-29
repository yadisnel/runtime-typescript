//! The bytes of the values that are copied by fields: each part after the other, with the least significant byte first.

/// Reads the parts of a value.
#[derive(Debug)]
pub struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    /// The next `length` bytes.
    ///
    /// # Panics
    ///
    /// When there are fewer, because the program was compiled for another version of the crate.
    pub fn next(&mut self, length: usize) -> &'a [u8] {
        let (next, rest) = self.0.split_at_checked(length).expect("the program and the crate have the same types");
        self.0 = rest;
        next
    }

    fn length(&mut self) -> usize {
        usize::try_from(u32::take(self)).unwrap_or(usize::MAX)
    }
}

/// A value that is copied.
pub trait Value: Sized {
    /// Adds its bytes.
    fn put(&self, out: &mut Vec<u8>);

    /// Reads it.
    fn take(from: &mut Reader<'_>) -> Self;

    /// Adds the bytes of several.
    fn put_all(all: &[Self], out: &mut Vec<u8>) {
        for one in all {
            one.put(out);
        }
    }

    /// Reads `count` of them.
    fn take_all(count: usize, from: &mut Reader<'_>) -> Vec<Self> {
        (0..count).map(|_| Self::take(from)).collect()
    }
}

macro_rules! numbers {
    ($($number:ty),*) => {$(
        impl Value for $number {
            fn put(&self, out: &mut Vec<u8>) {
                out.extend(self.to_le_bytes());
            }

            fn take(from: &mut Reader<'_>) -> Self {
                let mut bytes = [0; size_of::<Self>()];
                bytes.copy_from_slice(from.next(size_of::<Self>()));
                Self::from_le_bytes(bytes)
            }
        }
    )*};
}

numbers!(i32, i64, u32, u64, f32, f64);

impl Value for u8 {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(*self);
    }

    fn take(from: &mut Reader<'_>) -> Self {
        from.next(1)[0]
    }

    fn put_all(all: &[Self], out: &mut Vec<u8>) {
        out.extend_from_slice(all);
    }

    fn take_all(count: usize, from: &mut Reader<'_>) -> Vec<Self> {
        from.next(count).to_vec()
    }
}

impl Value for bool {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }

    fn take(from: &mut Reader<'_>) -> Self {
        u8::take(from) != 0
    }
}

/// Adds how many parts follow.
///
/// # Panics
///
/// When they are 2^32 or more.
fn put_length(length: usize, out: &mut Vec<u8>) {
    u32::try_from(length).expect("a list or a text of less than 4 GiB").put(out);
}

impl Value for String {
    fn put(&self, out: &mut Vec<u8>) {
        put_length(self.len(), out);
        out.extend_from_slice(self.as_bytes());
    }

    fn take(from: &mut Reader<'_>) -> Self {
        let length = from.length();
        Self::from_utf8_lossy(from.next(length)).into_owned()
    }
}

impl Value for crate::Bytes {
    fn put(&self, out: &mut Vec<u8>) {
        put_length(self.len(), out);
        out.extend_from_slice(self);
    }

    fn take(from: &mut Reader<'_>) -> Self {
        Vec::take(from).into()
    }
}

impl<T: Value> Value for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        put_length(self.len(), out);
        T::put_all(self, out);
    }

    fn take(from: &mut Reader<'_>) -> Self {
        let count = from.length();
        T::take_all(count, from)
    }
}

impl<T: Value> Value for Option<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.is_some().put(out);
        if let Some(value) = self {
            value.put(out);
        }
    }

    fn take(from: &mut Reader<'_>) -> Self {
        bool::take(from).then(|| T::take(from))
    }
}

/// The bytes of a value.
#[must_use]
pub fn encoded<T: Value>(value: &T) -> Vec<u8> {
    let mut out = Vec::new();
    value.put(&mut out);
    out
}

/// The value of its bytes.
#[must_use]
pub fn decoded<T: Value>(bytes: &[u8]) -> T {
    T::take(&mut Reader(bytes))
}

/// Says that an enum has no variant with this number.
///
/// # Panics
///
/// Always.
pub fn no_variant(number: u32) -> ! {
    panic!("the enum has no variant {number}: the program and the crate do not have the same types")
}
