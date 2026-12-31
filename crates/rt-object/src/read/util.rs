use std::ffi::CStr;
use std::marker::PhantomData;

use crate::pod::Pod;

/// A newtype for byte slices.
///
/// It has these important features:
/// - no methods that can panic, such as `Index`
/// - convenience methods for `Pod` types
///
/// A method that returns `None` leaves the slice empty.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Bytes<'data>(pub &'data [u8]);

impl<'data> Bytes<'data> {
    /// Return true if the byte slice is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Skip over the given number of bytes at the start of the byte slice.
    ///
    /// Modifies the byte slice to start after the bytes.
    pub fn skip(&mut self, offset: usize) -> Option<()> {
        self.read_bytes(offset).map(|_| ())
    }

    /// Return the given number of bytes at the start of the byte slice.
    ///
    /// Modifies the byte slice to start after the bytes.
    pub fn read_bytes(&mut self, count: usize) -> Option<&'data [u8]> {
        let parts = self.0.split_at_checked(count);
        self.0 = parts.map_or(&[], |(_, tail)| tail);
        parts.map(|(head, _)| head)
    }

    /// Return the given number of bytes at the given offset of the byte slice.
    pub fn read_bytes_at(mut self, offset: usize, count: usize) -> Option<&'data [u8]> {
        self.skip(offset)?;
        self.read_bytes(count)
    }

    /// Return a `Pod` type at the start of the byte slice.
    ///
    /// Modifies the byte slice to start after the bytes.
    pub fn read<T: Pod>(&mut self) -> Option<T> {
        T::read_from(&mut self.read_bytes(size_of::<T>())?)
    }

    /// Return a `Pod` type at the given offset of the byte slice.
    pub fn read_at<T: Pod>(mut self, offset: usize) -> Option<T> {
        self.skip(offset)?;
        self.read()
    }

    /// Return a table of the given number of `Pod` types at the start of the byte slice.
    ///
    /// Modifies the byte slice to start after the bytes.
    pub fn read_table<T: Pod>(&mut self, count: usize) -> Option<Table<'data, T>> {
        let size = count.saturating_mul(size_of::<T>());
        self.read_bytes(size).map(Table::new)
    }

    /// Read a null terminated string.
    ///
    /// Modifies the byte slice to start after the null byte. The string has no null byte.
    pub fn read_string(&mut self) -> Option<&'data [u8]> {
        let end = CStr::from_bytes_until_nul(self.0).map(CStr::count_bytes);
        let string = self.read_bytes(end.unwrap_or(usize::MAX))?;
        self.skip(1)?;
        Some(string)
    }

    /// Read a null terminated string at an offset.
    pub fn read_string_at(mut self, offset: usize) -> Option<&'data [u8]> {
        self.skip(offset)?;
        self.read_string()
    }
}

/// The part of `data` that starts at `offset` and has `size` bytes.
pub(crate) fn range(data: &[u8], offset: u64, size: u64) -> Option<&[u8]> {
    if size == 0 {
        return Some(&[]);
    }
    Bytes(data).read_bytes_at(offset.try_into().ok()?, size.try_into().ok()?)
}

/// Consecutive values of a `Pod` type, each decoded when it is asked for.
#[derive(Debug)]
pub struct Table<'data, T> {
    bytes: &'data [u8],
    marker: PhantomData<T>,
}

impl<T> Clone for Table<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Table<'_, T> {}

impl<T> Default for Table<'_, T> {
    fn default() -> Self {
        Table {
            bytes: &[],
            marker: PhantomData,
        }
    }
}

impl<'data, T: Pod> Table<'data, T> {
    /// The table in these bytes. Bytes at the end that do not fill an entry are left out.
    pub fn new(bytes: &'data [u8]) -> Self {
        Table {
            bytes,
            marker: PhantomData,
        }
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.bytes.len() / size_of::<T>()
    }

    /// Return true if the table has no entries.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The entry at the given index.
    pub fn get(&self, index: usize) -> Option<T> {
        Bytes(self.bytes).read_at(index.checked_mul(size_of::<T>())?)
    }

    /// The table of `count` entries from the one at `start`, or of those that there are.
    pub fn part(&self, start: usize, count: usize) -> Self {
        let len = self.len();
        let start = start.min(len);
        let end = start.saturating_add(count).min(len);
        let size = size_of::<T>();
        Table::new(&self.bytes[start * size..end * size])
    }

    /// Iterate over the entries.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = T> + Clone + use<'data, T> {
        let table = *self;
        // Every index is below the length, so no entry is missing.
        (0..self.len()).map(move |index| table.get(index).expect("an entry of the table"))
    }
}

/// A table of zero-terminated strings.
///
/// This is used for most file formats.
#[derive(Debug, Default, Clone, Copy)]
pub struct StringTable<'data>(Bytes<'data>);

impl<'data> StringTable<'data> {
    /// Interpret the given data as a string table.
    pub fn new(data: &'data [u8]) -> Self {
        StringTable(Bytes(data))
    }

    /// Return the string at the given offset.
    pub fn get(&self, offset: u32) -> Option<&'data [u8]> {
        self.0.read_string_at(usize::try_from(offset).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BigEndian as BE;
    use crate::endian::{U16, U32, U64};

    #[test]
    fn bytes() {
        let data = Bytes(&[0x01, 0x23, 0x45, 0x67]);
        let empty = Bytes(&[]);

        for (count, rest) in [(0, data), (4, empty)] {
            let mut bytes = data;
            assert_eq!(bytes.skip(count), Some(()));
            assert_eq!(bytes, rest);
            let mut bytes = data;
            assert_eq!(bytes.read_bytes(count), Some(&data.0[..count]));
            assert_eq!(bytes, rest);
        }
        let mut bytes = data;
        assert_eq!(bytes.skip(5), None);
        assert!(bytes.is_empty());

        assert_eq!(data.read_bytes_at(0, 0), Some(&[][..]));
        assert_eq!(data.read_bytes_at(4, 0), Some(&[][..]));
        assert_eq!(data.read_bytes_at(0, 4), Some(data.0));
        assert_eq!(data.read_bytes_at(1, 4), None);
        assert_eq!(data.read_bytes_at(5, 0), None);

        let mut bytes = data;
        assert_eq!(bytes.read::<U16<BE>>(), Some(U16::new(BE, 0x0123)));
        assert_eq!(bytes, Bytes(&[0x45, 0x67]));
        assert_eq!(data.read_at::<U16<BE>>(2), Some(U16::new(BE, 0x4567)));
        assert_eq!(data.read_at::<U16<BE>>(3), None);
        assert_eq!(data.read_at::<U16<BE>>(5), None);

        let mut bytes = data;
        assert_eq!(bytes.read::<U32<BE>>(), Some(U32::new(BE, 0x0123_4567)));
        assert!(bytes.is_empty());

        let mut bytes = data;
        assert_eq!(bytes.read::<U64<BE>>(), None);
        assert!(bytes.is_empty());
    }

    #[test]
    fn strings() {
        let data = Bytes(&[0x01, 0x02, 0x00, 0x04]);

        let mut bytes = data;
        assert_eq!(bytes.read_string(), Some(&data.0[..2]));
        assert_eq!(bytes.0, &data.0[3..]);
        assert_eq!(bytes.read_string(), None);
        assert!(bytes.is_empty());

        assert_eq!(data.read_string_at(0), Some(&data.0[..2]));
        assert_eq!(data.read_string_at(1), Some(&data.0[1..2]));
        assert_eq!(data.read_string_at(2), Some(&[][..]));
        assert_eq!(data.read_string_at(3), None);
        assert_eq!(data.read_string_at(9), None);
        assert_eq!(StringTable::new(data.0).get(1), Some(&data.0[1..2]));
        assert_eq!(StringTable::default().get(0), None);
    }

    #[test]
    fn tables() {
        let mut bytes = Bytes(&[0, 1, 0, 2, 0, 3, 9]);
        let table = bytes.read_table::<U16<BE>>(3).expect("three entries");
        assert_eq!(bytes.0, [9]);
        let values: Vec<u16> = table.iter().map(|value| value.get(BE)).collect();
        assert_eq!(values, [1, 2, 3]);
        assert_eq!(table.get(3), None);
        let part = |start, count| -> Vec<u16> {
            let part = table.part(start, count);
            part.iter().map(|value| value.get(BE)).collect()
        };
        assert_eq!([part(0, 2), part(2, 2)].concat(), values);
        assert!(part(9, 1).is_empty());
        assert_eq!(part(1, usize::MAX), [2, 3]);
        assert_eq!(table.get(usize::MAX), None);
        assert!(!table.is_empty());

        assert!(bytes.read_table::<U16<BE>>(1).is_none());
        assert!(bytes.read_table::<U16<BE>>(usize::MAX).is_none());
        assert_eq!(Table::<U16<BE>>::new(&[0, 1, 9]).len(), 1);
        assert!(Table::<U16<BE>>::default().clone().is_empty());
    }

    #[test]
    fn ranges() {
        assert_eq!(range(&[1, 2, 3], 1, 2), Some(&[2, 3][..]));
        assert_eq!(range(&[1, 2, 3], 2, 2), None);
        // An empty section can have any offset.
        assert_eq!(range(&[1, 2, 3], u64::MAX, 0), Some(&[][..]));
    }
}
