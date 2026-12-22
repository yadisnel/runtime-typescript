//! The language-specific data of a function (005 FR-005), which `rt_personality` reads: the calls with a landing pad, in
//! the format of GCC and LLVM. Every landing pad is the one of a `catch`: a `finally` of the IR gets the error, runs and
//! throws it again.

/// `DW_EH_PE_omit`: the landing pads are relative to the start of the function, and there is no table of types.
const OMIT: u8 = 0xFF;
/// `DW_EH_PE_uleb128`, the encoding of the call sites.
const ULEB128: u8 = 0x01;
/// The table of actions: one entry with a type, which is a `catch`, and nothing after it.
const ACTIONS: [u8; 2] = [1, 0];
/// The place of that entry, from 1.
const CATCH: u32 = 1;

/// A call that may throw to a landing pad of its function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallSite {
    /// The offset of its return address in the function.
    pub return_offset: u32,
    /// The offset of its landing pad.
    pub landing_pad: u32,
}

/// Writes `value` as an unsigned LEB128 number.
pub(crate) fn uleb128(out: &mut Vec<u8>, mut value: u32) {
    loop {
        let [low, ..] = value.to_le_bytes();
        value >>= 7;
        if value == 0 {
            out.push(low & 0x7F);
            return;
        }
        out.push(low | 0x80);
    }
}

/// The table of a function with these calls, in the order of their offsets. The other calls have no entry, and an error
/// thrown by them goes on to the caller.
#[must_use]
pub fn encode(sites: &[CallSite]) -> Vec<u8> {
    let mut table = Vec::new();
    for site in sites {
        // The unwinder looks for the byte before the return address, which is part of the call.
        for field in [site.return_offset - 1, 1, site.landing_pad, CATCH] {
            uleb128(&mut table, field);
        }
    }
    let mut out = vec![OMIT, OMIT, ULEB128];
    uleb128(&mut out, u32::try_from(table.len()).unwrap_or(u32::MAX));
    out.extend(table);
    out.extend(ACTIONS);
    out
}

#[cfg(test)]
mod tests {
    use super::{CallSite, encode};

    #[test]
    fn each_call_has_its_range_its_pad_and_the_catch() {
        let sites =
            [CallSite { return_offset: 8, landing_pad: 100 }, CallSite { return_offset: 301, landing_pad: 0x4000 }];
        let table = [7, 1, 100, 1, 0xAC, 0x02, 1, 0x80, 0x80, 0x01, 1];
        assert_eq!(encode(&sites), [&[0xFF, 0xFF, 1, 11], &table[..], &[1, 0]].concat());
    }

    #[test]
    fn a_table_without_calls_is_still_a_table() {
        assert_eq!(encode(&[]), [0xFF, 0xFF, 1, 0, 1, 0]);
    }
}
