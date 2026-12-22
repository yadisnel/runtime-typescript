//! The language-specific data of a compiled function (005 FR-005), in the format GCC and LLVM write: a table of call
//! sites with their landing pads, and the actions of each one. Cranelift builds write the same tables.
//!
//! A `catch` of TypeScript catches every error, so the types of the actions do not matter: an action with a type is a
//! `catch`, and one without is a `finally`.

/// What a function has for an exception thrown at a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Landing {
    /// Nothing: the exception goes on to the caller.
    None,
    /// The landing pad of a `finally`, which goes on with the unwinding.
    Cleanup(usize),
    /// The landing pad of a `catch`.
    Catch(usize),
}

/// The pointer encodings of DWARF that the tables use.
const OMIT: u8 = 0xFF;
const ULEB128: u8 = 0x01;
const UDATA4: u8 = 0x03;

/// Reads the tables from an address up.
struct Reader(*const u8);

impl Reader {
    /// # Safety
    ///
    /// Each read stays inside the tables of the function.
    unsafe fn byte(&mut self) -> u8 {
        // SAFETY: the caller's contract.
        let byte = unsafe { self.0.read() };
        self.0 = self.0.wrapping_add(1);
        byte
    }

    /// A LEB128 number, and how many bits of it were written.
    ///
    /// # Safety
    ///
    /// As for `byte`.
    unsafe fn leb128(&mut self) -> (u64, u32, u8) {
        let (mut value, mut shift) = (0, 0);
        loop {
            // SAFETY: the caller's contract.
            let byte = unsafe { self.byte() };
            value |= u64::from(byte & 0x7F).unbounded_shl(shift);
            shift += 7;
            if byte & 0x80 == 0 {
                return (value, shift, byte);
            }
        }
    }

    /// # Safety
    ///
    /// As for `byte`.
    unsafe fn unsigned(&mut self) -> usize {
        // SAFETY: the caller's contract. The targets have 64-bit addresses.
        usize::from_ne_bytes(unsafe { self.leb128() }.0.to_ne_bytes())
    }

    /// # Safety
    ///
    /// As for `byte`.
    unsafe fn signed(&mut self) -> isize {
        // SAFETY: the caller's contract.
        let (value, bits, last) = unsafe { self.leb128() };
        let sign = if last & 0x40 == 0 { 0 } else { u64::MAX.unbounded_shl(bits) };
        isize::from_ne_bytes((value | sign).to_ne_bytes())
    }

    /// An offset of the call-site table.
    ///
    /// # Safety
    ///
    /// As for `byte`.
    unsafe fn offset(&mut self, encoding: u8) -> usize {
        // SAFETY: the caller's contract.
        unsafe {
            match encoding {
                ULEB128 => self.unsigned(),
                UDATA4 => u32::from_le_bytes([self.byte(), self.byte(), self.byte(), self.byte()]) as usize,
                other => panic!("rt: the call sites of a function have the unknown encoding {other:#x}"),
            }
        }
    }
}

/// Whether the actions from the entry `action` (from 1) of the table at `actions` have a `catch`.
///
/// # Safety
///
/// The entry is one of the table.
unsafe fn has_catch(actions: *const u8, action: usize) -> bool {
    let mut at = actions.wrapping_add(action - 1);
    loop {
        let mut reader = Reader(at);
        // SAFETY: the caller's contract; each entry says how far the next one is.
        unsafe {
            if reader.signed() > 0 {
                return true;
            }
            at = reader.0;
            match reader.signed() {
                0 => return false,
                next => at = at.wrapping_offset(next),
            }
        }
    }
}

/// What the function that starts at `start` has for an exception thrown by the call at `ip`.
///
/// # Safety
///
/// `lsda` is null or the language-specific data of the function.
pub(crate) unsafe fn landing(lsda: *const u8, start: usize, ip: usize) -> Landing {
    if lsda.is_null() {
        return Landing::None;
    }
    let mut reader = Reader(lsda);
    // SAFETY: the caller's contract; the tables are read in their order.
    unsafe {
        let pads_encoding = reader.byte();
        assert!(pads_encoding == OMIT, "rt: the landing pads of a function are not relative to its start");
        if reader.byte() != OMIT {
            // The distance to the table of types, which is not read.
            reader.unsigned();
        }
        let encoding = reader.byte();
        let length = reader.unsigned();
        let actions = reader.0.wrapping_add(length);
        while reader.0 < actions {
            let (from, len) = (reader.offset(encoding), reader.offset(encoding));
            let (pad, action) = (reader.offset(encoding), reader.unsigned());
            if !(start + from..start + from + len).contains(&ip) {
                continue;
            }
            return match (pad, action) {
                (0, _) => Landing::None,
                (pad, 0) => Landing::Cleanup(start + pad),
                (pad, action) if has_catch(actions, action) => Landing::Catch(start + pad),
                (pad, _) => Landing::Cleanup(start + pad),
            };
        }
    }
    Landing::None
}

#[cfg(test)]
mod tests {
    use super::{Landing, OMIT, UDATA4, ULEB128, landing};

    const START: usize = 0x1000;
    /// The start, the length, the landing pad and the action of each call site.
    const SITES: [[u8; 4]; 5] = [[0, 4, 0, 0], [4, 4, 0x20, 0], [8, 8, 0x30, 1], [16, 4, 0x40, 3], [24, 4, 0x50, 5]];
    /// Entry 1: a type, the end. Entry 3: no type, the end. Entry 5: no type, then entry 1, 5 bytes back.
    const ACTIONS: [u8; 6] = [1, 0, 0, 0, 0, 0x7B];

    fn uleb(sites: &[[u8; 4]]) -> Vec<u8> {
        sites.concat()
    }

    fn udata4(sites: &[[u8; 4]]) -> Vec<u8> {
        sites.iter().flat_map(|[a, b, c, action]| [*a, 0, 0, 0, *b, 0, 0, 0, *c, 0, 0, 0, *action]).collect()
    }

    fn tables(types: &[u8], encoding: u8, sites: &[u8]) -> Vec<u8> {
        let length = u8::try_from(sites.len()).expect("a short table");
        [&[OMIT], types, &[encoding, length], sites, &ACTIONS].concat()
    }

    fn find(tables: &[u8], at: usize) -> Landing {
        // SAFETY: each test passes whole tables.
        unsafe { landing(tables.as_ptr(), START, START + at) }
    }

    #[test]
    fn each_call_has_the_landing_of_its_site() {
        let uleb = tables(&[OMIT], ULEB128, &uleb(&SITES));
        // The table of types is at a distance of 300 bytes, written in two.
        let udata4 = tables(&[0, 0xAC, 0x02], UDATA4, &udata4(&SITES));
        for tables in [uleb, udata4] {
            assert_eq!([0, 3].map(|at| find(&tables, at)), [Landing::None; 2]);
            assert_eq!([4, 7].map(|at| find(&tables, at)), [Landing::Cleanup(START + 0x20); 2]);
            assert_eq!([8, 15].map(|at| find(&tables, at)), [Landing::Catch(START + 0x30); 2]);
            assert_eq!(find(&tables, 16), Landing::Cleanup(START + 0x40), "an action without a type");
            assert_eq!(find(&tables, 24), Landing::Catch(START + 0x50), "a `catch` around a `finally`");
            assert_eq!([20, 28, 5000].map(|at| find(&tables, at)), [Landing::None; 3]);
        }
    }

    #[test]
    fn a_function_without_tables_has_nothing() {
        // SAFETY: null is allowed.
        assert_eq!(unsafe { landing(std::ptr::null(), START, START) }, Landing::None);
    }

    #[test]
    #[should_panic(expected = "the unknown encoding 0x2")]
    fn an_unknown_encoding_stops_the_process() {
        find(&tables(&[OMIT], 0x02, &uleb(&SITES)), 0);
    }

    #[test]
    #[should_panic(expected = "not relative to its start")]
    fn landing_pads_are_relative_to_the_function() {
        find(&[0, 0], 0);
    }
}
