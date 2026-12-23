//! crates: rt-abi, rt-jsnum
//! The number parsing and formatting of 004 (FR-009, FR-010, SC-003): any bytes read as text never make a parser
//! panic, with every radix; a text of hexadecimal digits is the double of its whole number; and the first eight bytes read as a double print with `toString` and `toExponential()`
//! to text that reads back as the same double.

use rt_abi::num_format::{to_exponential, to_string};
use rt_abi::num_parse::{parse_float, parse_int, to_number};

/// Checks the input.
pub fn fuzz(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    let _ = to_number(&text);
    let _ = parse_float(&text);
    for radix in [0, 2, 8, 10, 16, 36, 37] {
        let _ = parse_int(&text, radix);
    }
    let hex: String = data.iter().take(300).map(|byte| format!("{byte:02x}")).collect();
    if let Some(whole) = rt_jsnum::bigint::BigInt::parse(&format!("0x{hex}")) {
        assert_eq!(to_number(&format!("0x{hex}")).to_bits(), whole.to_f64().to_bits(), "{hex}");
    }
    if let Some(bytes) = data.get(..8) {
        let x = f64::from_bits(u64::from_le_bytes(bytes.try_into().unwrap_or([0; 8])));
        if x.is_finite() {
            for written in [to_string(x), to_exponential(x, None).unwrap_or_default()] {
                assert_eq!(to_number(&written).to_bits(), if x == 0.0 { 0 } else { x.to_bits() }, "{written}");
            }
        }
    }
}
