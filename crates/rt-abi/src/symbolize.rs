//! From the address of an instruction to its function, file, line and column, with the table `.rt_lines`
//! that the compiler adds to the executable (`contracts/rt-lines.md`).

use std::cell::Cell;
use std::sync::OnceLock;
use std::thread::LocalKey;

/// The magic number and the version of the tables this module reads.
const MAGIC: [u8; 4] = *b"RTLN";
const VERSION: u16 = 2;
/// The bytes of the fixed fields, and of the start, the size and the record of a function.
const HEADER: usize = 20;
const FUNCTION: usize = 12;
/// The bit of a function that is not in the source.
const HIDDEN: u64 = 1;
/// The bits of a row that says another file and another inlined call.
const FILE: u64 = 1;
const CALL: u64 = 2;
/// The numbers of an inlined call: its flags, its name, its file, its line, its column and the call it is in.
const CALL_FIELDS: u64 = 6;

/// The place in the source of an instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location<'t> {
    /// The function, as a stack shows it.
    pub function: &'t str,
    /// Whether the compiler added the function.
    pub hidden: bool,
    /// The path of the file from the root of the project, or `rt:<module>/<file>.ts` in the standard library.
    pub file: &'t str,
    /// The line, from 1.
    pub line: u32,
    /// The column, from 1.
    pub column: u32,
}

impl Location<'_> {
    /// Whether the function is one of the standard library.
    #[must_use]
    pub fn is_standard(&self) -> bool {
        self.file.starts_with("rt:")
    }
}

/// The bytes of a table.
#[derive(Clone, Copy, Debug)]
struct Lines<'t> {
    bytes: &'t [u8],
    /// How many functions it has, and where the places of the files start.
    functions: u32,
    files: usize,
}

/// A table of lines, with its functions by their start: the linker gives them their order in memory.
#[derive(Debug)]
pub struct Table<'t> {
    lines: Lines<'t>,
    order: Vec<u32>,
}

/// Reads the variable part of a table.
struct Reader<'t> {
    bytes: &'t [u8],
    at: usize,
}

impl<'t> Reader<'t> {
    /// The bits of a LEB128 number, how many they are, and whether it is negative when it has a sign.
    fn leb128(&mut self) -> Option<(u64, u32, bool)> {
        let (mut value, mut shift) = (0, 0);
        loop {
            let byte = *self.bytes.get(self.at)?;
            self.at += 1;
            value |= u64::from(byte & 0x7F).checked_shl(shift)?;
            shift += 7;
            if byte & 0x80 == 0 {
                return Some((value, shift, byte & 0x40 != 0));
            }
        }
    }

    fn unsigned(&mut self) -> Option<u64> {
        self.leb128().map(|(value, ..)| value)
    }

    fn number(&mut self) -> Option<u32> {
        u32::try_from(self.unsigned()?).ok()
    }

    fn signed(&mut self) -> Option<i64> {
        let (value, bits, negative) = self.leb128()?;
        let sign = if negative { u64::MAX.unbounded_shl(bits) } else { 0 };
        Some((value | sign).cast_signed())
    }

    fn text(&mut self) -> Option<&'t str> {
        let length = self.number()? as usize;
        std::str::from_utf8(self.bytes.get(self.at..self.at + length)?).ok()
    }
}

impl<'t> Lines<'t> {
    /// The table with these bytes, or `None` when they are not one of this version.
    fn new(bytes: &'t [u8]) -> Option<Self> {
        let mut lines = Self { bytes, functions: 0, files: 0 };
        let version = u16::from_le_bytes([*bytes.get(4)?, *bytes.get(5)?]);
        if bytes[..4] != MAGIC || version != VERSION || lines.word(8)? as usize != bytes.len() {
            return None;
        }
        lines.functions = lines.word(12)?;
        lines.files = HEADER + lines.functions as usize * FUNCTION;
        let end = lines.files + lines.word(16)? as usize * 4;
        (end <= bytes.len()).then_some(lines)
    }

    fn word(&self, at: usize) -> Option<u32> {
        self.bytes.get(at..)?.first_chunk().map(|bytes| u32::from_le_bytes(*bytes))
    }

    fn field(&self, function: u32, field: usize) -> Option<u32> {
        self.word(HEADER + function as usize * FUNCTION + field)
    }

    /// The distance from the table to a function.
    fn start(&self, function: u32) -> Option<i32> {
        self.field(function, 0).map(u32::cast_signed)
    }

    /// The distance from the table to `address`; no function is farther than 2 GiB.
    fn distance(&self, address: usize) -> Option<i32> {
        i32::try_from(address.wrapping_sub(self.bytes.as_ptr().addr()).cast_signed()).ok()
    }

    /// How far into `function` the instruction at `distance` from the table is, when it is in it.
    fn offset(&self, function: u32, distance: i32) -> Option<u32> {
        let start = self.start(function)?;
        let offset = distance.abs_diff(start);
        (distance >= start && offset < self.field(function, 4)?).then_some(offset)
    }

    fn reader(&self, at: u32) -> Reader<'t> {
        Reader { bytes: self.bytes, at: at as usize }
    }

    /// The frames of the instruction `offset` bytes into `function`.
    fn frames(&self, function: u32, offset: u32) -> Option<Frames<'t>> {
        let mut frames = Frames { lines: *self, record: self.field(function, 8)?, place: None };
        let mut rows = frames.rows()?;
        let count = rows.unsigned()?;
        let mut at = 0_u64;
        let mut place = Place::default();
        for _ in 0..count {
            let step = rows.unsigned()?;
            at = at.checked_add(step >> 2)?;
            if at > u64::from(offset) {
                break;
            }
            if step & FILE != 0 {
                place.file = rows.number()?;
            }
            if step & CALL != 0 {
                place.call = rows.number()?;
            }
            place.line = place.line.checked_add(rows.signed()?)?;
            place.column = rows.number()?;
        }
        frames.place = Some(place);
        Some(frames)
    }
}

/// A place in the numbers of the table: `call` is the inlined call that brought the code, from 1, or 0.
#[derive(Clone, Copy, Debug, Default)]
struct Place {
    file: u32,
    line: i64,
    column: u32,
    call: u32,
}

/// The calls that an instruction is part of, the innermost first: those whose functions the compiler inlined, and then
/// the function that has the code.
#[derive(Clone, Debug)]
pub struct Frames<'t> {
    lines: Lines<'t>,
    record: u32,
    place: Option<Place>,
}

impl<'t> Frames<'t> {
    /// The record of the function at the start of the inlined call `call`, or of the function itself for 0.
    fn of(&self, call: u32) -> Option<Reader<'t>> {
        let mut record = self.lines.reader(self.record);
        if call == 0 {
            return Some(record);
        }
        record.unsigned()?;
        record.unsigned()?;
        if call > record.number()? {
            return None;
        }
        for _ in 0..u64::from(call - 1) * CALL_FIELDS {
            record.unsigned()?;
        }
        Some(record)
    }

    /// The record at the number of rows.
    fn rows(&self) -> Option<Reader<'t>> {
        let mut record = self.lines.reader(self.record);
        record.unsigned()?;
        record.unsigned()?;
        for _ in 0..u64::from(record.number()?) * CALL_FIELDS {
            record.unsigned()?;
        }
        Some(record)
    }

    fn location(&self, place: Place) -> Option<(Location<'t>, Option<Place>)> {
        let mut record = self.of(place.call)?;
        let hidden = record.unsigned()? & HIDDEN != 0;
        let function = self.lines.reader(record.number()?).text()?;
        let file = self.lines.word(self.lines.files + place.file as usize * 4)?;
        let file = self.lines.reader(file).text()?;
        let location = Location { function, hidden, file, line: u32::try_from(place.line).ok()?, column: place.column };
        if place.call == 0 {
            return Some((location, None));
        }
        let [file, line, column, call] = [record.number()?, record.number()?, record.number()?, record.number()?];
        // A call is in the code of one before it, or of the function.
        let around = Place { file, line: line.into(), column, call };
        Some((location, Some(around).filter(|around| around.call < place.call)))
    }
}

impl<'t> Iterator for Frames<'t> {
    type Item = Location<'t>;

    fn next(&mut self) -> Option<Location<'t>> {
        let place = self.place.take()?;
        let (location, around) = self.location(place)?;
        self.place = around;
        Some(location)
    }
}

impl<'t> Table<'t> {
    /// The table with these bytes, or `None` when they are not one of this version.
    #[must_use]
    pub fn new(bytes: &'t [u8]) -> Option<Self> {
        let lines = Lines::new(bytes)?;
        let mut order: Vec<u32> = (0..lines.functions).collect();
        order.sort_by_key(|function| lines.start(*function));
        Some(Self { lines, order })
    }

    /// The frames of the instruction at `address`; `None` when it is not in a function of the table.
    #[must_use]
    pub fn find(&self, address: usize) -> Option<Frames<'t>> {
        let (function, offset) = self.function(address)?;
        self.lines.frames(function, offset)
    }

    /// The function with the instruction at `address`, and how far into it that is.
    fn function(&self, address: usize) -> Option<(u32, u32)> {
        let distance = self.lines.distance(address)?;
        let after = self.order.partition_point(|function| self.lines.start(*function) <= Some(distance));
        let function = *self.order.get(after.checked_sub(1)?)?;
        Some((function, self.lines.offset(function, distance)?))
    }
}

/// The table of the program as it is in memory, and the table once something looks for a place.
static PROGRAM: OnceLock<&'static [u8]> = OnceLock::new();
static TABLE: OnceLock<Option<Table<'static>>> = OnceLock::new();

/// Tells where the table of the program is, before the cores start.
///
/// # Safety
///
/// `table` is the symbol `rt_program_lines` of the program, whose bytes stay for the rest of the process.
///
/// # Panics
///
/// When it was told already.
pub unsafe fn set_table(table: *const u8) {
    // SAFETY: the caller's contract; the length is at byte 8.
    let bytes = unsafe {
        let length = u32::from_le_bytes(table.add(8).cast::<[u8; 4]>().read());
        std::slice::from_raw_parts(table, length as usize)
    };
    assert!(PROGRAM.set(bytes).is_ok(), "the table of lines is set twice");
}

fn program() -> Option<&'static Table<'static>> {
    let table = PROGRAM.get()?;
    TABLE.get_or_init(|| Table::new(table)).as_ref()
}

/// The frames of the instruction at `address`, when it is compiled TypeScript; the first one is its place in the source.
#[must_use]
pub fn locate(address: usize) -> Option<Frames<'static>> {
    program()?.find(address)
}

/// The same as [`locate`] for a signal handler: it allocates nothing and waits for nobody, and looks at the functions one
/// by one.
#[must_use]
pub fn locate_in_signal(address: usize) -> Option<Frames<'static>> {
    let lines = Lines::new(PROGRAM.get()?)?;
    let distance = lines.distance(address)?;
    let in_function = |function| Some((function, lines.offset(function, distance)?));
    let (function, offset) = (0..lines.functions).find_map(in_function)?;
    lines.frames(function, offset)
}

/// Whether the call that returns to `address` is in compiled code. Without a table nobody knows, and it may be.
#[must_use]
pub fn is_compiled(address: usize) -> bool {
    program().is_none_or(|table| known(&KNOWN, address, || table.function(address.wrapping_sub(1)).is_some()))
}

/// How many answers of [`is_compiled`] a thread keeps.
const KEPT: usize = 256;
/// The bit of a kept address that is in compiled code. No address of code has it.
const COMPILED: usize = 1 << (usize::BITS - 1);

type Known = LocalKey<[Cell<usize>; KEPT]>;

thread_local! {
    /// The last addresses that [`is_compiled`] answered for: the errors of a program are made in few places. Each answer
    /// is one word, so a signal handler finds it whole.
    static KNOWN: [Cell<usize>; KEPT] = const { [const { Cell::new(0) }; KEPT] };
}

/// Whether `address` is in compiled code, from `known` or else from `find`.
fn known(known: &'static Known, address: usize, find: impl FnOnce() -> bool) -> bool {
    known.with(|known| {
        // The instructions of arm64 have four bytes.
        let place = &known[(address >> 2) % KEPT];
        let kept = place.get();
        if address != 0 && kept & !COMPILED == address {
            return kept & COMPILED != 0;
        }
        let compiled = find();
        place.set(if compiled { address | COMPILED } else { address });
        compiled
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::{COMPILED, KEPT, Location, Table, known};

    #[test]
    fn an_answer_is_kept_until_another_address_takes_its_place() {
        thread_local! {
            static OWN: [Cell<usize>; KEPT] = const { [const { Cell::new(0) }; KEPT] };
        }
        let (one, same_place) = (0x1000, 0x1000 + 4 * KEPT);
        assert!(known(&OWN, one, || true));
        assert!(known(&OWN, one, || panic!("it is kept")));
        assert!(!known(&OWN, same_place, || false));
        assert!(!known(&OWN, same_place, || panic!("it is kept")));
        assert!(!known(&OWN, one, || false), "the other address took its place");
        // No call returns to the address 0, which is what an empty place has.
        assert!(known(&OWN, 0, || true));
        assert_eq!(0x7fff_ffff_ffff & COMPILED, 0);
    }

    /// How far the functions `f` and `g` are from the table, in the order the table has them.
    const STARTS: [i32; 2] = [100_000, -200];

    /// A table with `f`, of 8 bytes, at 1:2 of `a.ts`, and `g`, of 200, which the compiler added, at 70:200 of `rt:b.ts`
    /// and from byte 130 on at 6:1 of `a.ts`, in the code of `f`.
    fn table() -> Vec<u8> {
        let texts = [&b"\x04a.ts"[..], b"\x07rt:b.ts", b"\x01f", b"\x01g"];
        let first = 20 + 2 * 12 + 2 * 4;
        let places: Vec<u8> = texts
            .iter()
            .scan(first, |at, text| Some(std::mem::replace(at, *at + u8::try_from(text.len()).unwrap())))
            .collect();
        let records =
            // `f` was inlined in `g`, at 9:3 of `rt:b.ts`, for the code from byte 130 on.
            [
                vec![0, places[2], 0, 1, 0, 1, 2],
                vec![1, places[3], 1, 0, places[2], 1, 9, 3, 0, 2, 1, 1, 0xC6, 0, 0xC8, 1, 0x8B, 4, 0, 1, 0x40, 1],
            ];
        let start = u32::from(first) + texts.iter().map(|text| u32::try_from(text.len()).unwrap()).sum::<u32>();
        let second = start + u32::try_from(records[0].len()).unwrap();
        let size = second + u32::try_from(records[1].len()).unwrap();
        let [f, g] = STARTS.map(i32::cast_unsigned);
        let words = [size, 2, 2, f, 8, start, g, 200, second, places[0].into(), places[1].into()];
        let words = words.iter().flat_map(|word: &u32| word.to_le_bytes()).collect();
        [b"RTLN\x02\0\0\0".to_vec(), words, texts.concat(), records.concat()].concat()
    }

    /// The place `offset` bytes after the start `start` of a function.
    fn find<'t>(table: &Table<'t>, start: i32, offset: usize) -> Option<Location<'t>> {
        all(table, start, offset).first().copied()
    }

    fn all<'t>(table: &Table<'t>, start: i32, offset: usize) -> Vec<Location<'t>> {
        let address = table.lines.bytes.as_ptr().addr().wrapping_add_signed(start as isize) + offset;
        table.find(address).into_iter().flatten().collect()
    }

    #[test]
    fn an_address_is_looked_for_in_the_order_of_memory() {
        let bytes = table();
        let table = Table::new(&bytes).expect("a table");
        let f = Location { function: "f", hidden: false, file: "a.ts", line: 1, column: 2 };
        let g = Location { function: "g", hidden: true, file: "rt:b.ts", line: 70, column: 200 };
        let [at_f, at_g] = STARTS;
        assert_eq!([0, 7, 8].map(|offset| find(&table, at_f, offset)), [Some(f), Some(f), None]);
        let later = Location { line: 6, column: 1, ..f };
        assert_eq!([0, 129, 130, 199].map(|offset| find(&table, at_g, offset)), [g, g, later, later].map(Some));
        assert_eq!(all(&table, at_g, 130), [later, Location { line: 9, column: 3, ..g }]);
        assert_eq!([find(&table, at_g, 200), find(&table, at_g - 1, 0)], [None; 2]);
        assert!(table.find(0).is_none());
        assert!(g.is_standard() && !f.is_standard());
    }

    #[test]
    fn what_is_not_a_table_has_no_places() {
        let bytes = table();
        for end in 0..bytes.len() {
            assert!(Table::new(&bytes[..end]).is_none(), "{end} bytes");
        }
        for at in [0, 4, 8] {
            let mut other = bytes.clone();
            other[at] ^= 1;
            assert!(Table::new(&other).is_none(), "byte {at}");
        }
    }

    #[test]
    fn a_damaged_table_does_not_stop_the_process() {
        let bytes = table();
        for at in 0..bytes.len() {
            for bits in [0x01, 0x40, 0x80, 0xFF] {
                let mut damaged = bytes.clone();
                damaged[at] ^= bits;
                let Some(table) = Table::new(&damaged) else { continue };
                for start in STARTS {
                    let _ = all(&table, start, 130);
                }
            }
        }
    }
}
