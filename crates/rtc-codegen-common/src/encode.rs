//! An object as the bytes that the cache of the compiler keeps. The key of an entry has the version of the
//! toolchain, so the form changes freely between versions.

use rtc_ir::{InlinedCall, Span};

use crate::backend::ObjectFile;
use crate::constants::ConstantEntry;
use crate::rt_lines::{FunctionLines, LineFragment, Row};
use crate::type_tables::{GlobalEntry, TypeEntry, TypeFragment};

impl ObjectFile {
    /// The object as bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::default();
        out.text(&self.name);
        out.bytes(&self.bytes);
        out.list(&self.lines.files, |out, file| out.text(file));
        out.list(&self.lines.functions, |out, function| {
            out.text(&function.symbol);
            out.text(&function.copy);
            out.number(function.size);
            out.list(&function.inlined, |out, call| {
                out.text(&call.function);
                out.span(call.span);
                out.span(call.at);
            });
            out.list(&function.rows, |out, row| {
                out.numbers([row.offset, row.file, row.line, row.column, row.call]);
            });
        });
        out.types(&self.types);
        out.0
    }

    /// The object that [`encode`](Self::encode) wrote as `bytes`; `None` when they are something else.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut from = Reader(bytes);
        let object = Self {
            name: from.text()?,
            bytes: from.bytes()?.to_vec(),
            lines: LineFragment {
                files: from.list(Reader::text)?,
                functions: from.list(|from| {
                    Some(FunctionLines {
                        symbol: from.text()?,
                        copy: from.text()?,
                        size: from.number()?,
                        inlined: from.list(Reader::inlined)?,
                        rows: from.list(Reader::row)?,
                    })
                })?,
            },
            types: from.types()?,
        };
        from.0.is_empty().then_some(object)
    }
}

impl TypeFragment {
    /// The fragment as bytes, for the key of the program object, which is made from the fragments.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::default();
        out.types(self);
        out.0
    }
}

/// Numbers take four bytes; a text, some bytes and a list have their length before them.
#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn number(&mut self, number: u32) {
        self.0.extend_from_slice(&number.to_le_bytes());
    }

    fn numbers<const N: usize>(&mut self, numbers: [u32; N]) {
        for number in numbers {
            self.number(number);
        }
    }

    fn span(&mut self, span: Span) {
        self.numbers([span.file, span.line, span.column, span.call]);
    }

    fn length(&mut self, length: usize) {
        self.0.extend_from_slice(&(length as u64).to_le_bytes());
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.length(bytes.len());
        self.0.extend_from_slice(bytes);
    }

    fn text(&mut self, text: &str) {
        self.bytes(text.as_bytes());
    }

    fn list<T, R>(&mut self, items: &[T], mut item: impl FnMut(&mut Self, &T) -> R) {
        self.length(items.len());
        for each in items {
            item(self, each);
        }
    }

    /// A list of one item, or of none.
    fn optional<T>(&mut self, value: Option<&T>, mut write: impl FnMut(&mut Self, &T)) {
        self.list(value.as_slice(), |out, value| write(out, value));
    }

    fn types(&mut self, types: &TypeFragment) {
        self.list(&types.types, |out, ty| {
            out.text(&ty.key);
            out.optional(ty.extends.as_ref(), |out, parent| out.text(parent));
            out.number(ty.size);
            out.list(&ty.pointers, |out, at| out.number(*at));
            out.list(&ty.places, |out, word| out.number(*word));
            out.optional(ty.vtable.as_ref(), |out, slots| {
                out.list(slots, |out, slot| out.optional(slot.as_ref(), |out, function| out.text(function)));
            });
        });
        self.list(&types.globals, |out, global| {
            out.text(&global.name);
            out.list(&global.pointers, |out, at| out.number(*at));
        });
        self.list(&types.constants, |out, constant| {
            out.text(&constant.name);
            out.bytes(&constant.bytes);
            for places in [&constant.types, &constant.vtables] {
                out.list(places, |out, (at, key)| {
                    out.number(*at);
                    out.text(key);
                });
            }
            out.list(&constant.addresses, |out, (at, target)| out.numbers([*at, *target]));
        });
        let asked: Vec<&String> = types.asked.iter().collect();
        self.list(&asked, |out, key| out.text(key));
        let lists: Vec<&Vec<String>> = types.lists.iter().collect();
        self.list(&lists, |out, keys| out.list(keys, |out, key| out.text(key)));
    }
}

/// What is left to read.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn numbers<const N: usize>(&mut self) -> Option<[u32; N]> {
        let mut out = [0; N];
        for number in &mut out {
            *number = self.number()?;
        }
        Some(out)
    }

    fn length(&mut self) -> Option<usize> {
        usize::try_from(u64::from_le_bytes(self.take(8)?.try_into().ok()?)).ok()
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let length = self.length()?;
        self.take(length)
    }

    fn text(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?.to_vec()).ok()
    }

    fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        // The items are read one by one, so a wrong length ends at the end of the bytes and reserves no memory.
        (0..self.length()?).map(|_| item(self)).collect()
    }

    /// The one item of an optional value, or none, in a list; `None` when the bytes hold something else.
    fn optional<T>(&mut self, read: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        self.list(read).filter(|items| items.len() <= 1)
    }

    fn row(&mut self) -> Option<Row> {
        let [offset, file, line, column, call] = self.numbers()?;
        Some(Row { offset, file, line, column, call })
    }

    fn span(&mut self) -> Option<Span> {
        let [file, line, column, call] = self.numbers()?;
        Some(Span { file, line, column, call })
    }

    fn inlined(&mut self) -> Option<InlinedCall> {
        Some(InlinedCall { function: self.text()?, span: self.span()?, at: self.span()? })
    }

    fn types(&mut self) -> Option<TypeFragment> {
        let types = self.list(|from| {
            Some(TypeEntry {
                key: from.text()?,
                extends: from.optional(Self::text)?.pop(),
                size: from.number()?,
                pointers: from.list(Self::number)?,
                places: from.list(Self::number)?,
                vtable: from.optional(|from| from.list(|from| Some(from.optional(Self::text)?.pop())))?.pop(),
            })
        })?;
        let globals = self.list(|from| Some(GlobalEntry { name: from.text()?, pointers: from.list(Self::number)? }))?;
        let place = |from: &mut Self| Some((from.number()?, from.text()?));
        let constants = self.list(|from| {
            Some(ConstantEntry {
                name: from.text()?,
                bytes: from.bytes()?.to_vec(),
                types: from.list(place)?,
                vtables: from.list(place)?,
                addresses: from.list(|from| from.numbers().map(|[at, target]| (at, target)))?,
            })
        })?;
        let asked = self.list(Self::text)?.into_iter().collect();
        let lists = self.list(|from| from.list(Self::text))?.into_iter().collect();
        Some(TypeFragment { types, globals, constants, asked, lists })
    }
}

#[cfg(test)]
mod tests {
    use rtc_ir::{InlinedCall, Span};

    use super::{ConstantEntry, FunctionLines, GlobalEntry, LineFragment, ObjectFile, Row, TypeEntry, TypeFragment};

    fn object() -> ObjectFile {
        let entry = |key: &str, extends: Option<&str>, vtable| TypeEntry {
            key: key.to_owned(),
            extends: extends.map(str::to_owned),
            size: 24,
            pointers: vec![8, 17],
            places: vec![8, 256],
            vtable,
        };
        let row = Row { offset: 1, file: 0, line: 2, column: 3, call: 1 };
        let place = |call| Span { file: 0, line: 4, column: 5, call };
        let inlined = vec![InlinedCall { function: "g".to_owned(), span: place(0), at: place(1) }];
        ObjectFile {
            name: "src/año.ts".to_owned(),
            bytes: vec![0x7f, b'E', b'L', b'F'],
            lines: LineFragment {
                files: vec!["src/año.ts".to_owned()],
                functions: vec![FunctionLines {
                    symbol: "f".to_owned(),
                    copy: ".specialized.1".to_owned(),
                    size: 9,
                    inlined,
                    rows: vec![row, row],
                }],
            },
            types: TypeFragment {
                types: vec![entry("A", None, None), entry("B", Some("A"), Some(vec![None, Some("m".to_owned())]))],
                globals: vec![GlobalEntry { name: "g".to_owned(), pointers: Vec::new() }],
                constants: vec![ConstantEntry {
                    name: "c".to_owned(),
                    bytes: vec![1, 2],
                    types: vec![(0, "A".to_owned())],
                    vtables: vec![(8, "A".to_owned())],
                    addresses: vec![(16, 0)],
                }],
                asked: ["array<f64>".to_owned()].into(),
                lists: [vec!["B".to_owned(), "A".to_owned()]].into(),
            },
        }
    }

    #[test]
    fn an_object_is_read_as_it_was_written() {
        let object = object();
        assert_eq!(ObjectFile::decode(&object.encode()), Some(object));
        let empty = ObjectFile {
            name: String::new(),
            bytes: Vec::new(),
            lines: LineFragment::default(),
            types: TypeFragment::default(),
        };
        assert_eq!(ObjectFile::decode(&empty.encode()), Some(empty));
    }

    #[test]
    fn other_bytes_are_no_object() {
        let bytes = object().encode();
        for length in 0..bytes.len() {
            assert_eq!(ObjectFile::decode(&bytes[..length]), None, "the first {length} bytes");
        }
        assert_eq!(ObjectFile::decode(&[&bytes[..], &[0]].concat()), None);
        // Whatever a changed byte gives, it ends.
        for at in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[at] ^= 0xff;
            assert_ne!(ObjectFile::decode(&changed), Some(object()), "the byte {at}");
        }
    }
}
